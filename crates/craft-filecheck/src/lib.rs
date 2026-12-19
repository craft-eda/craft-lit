//! literal matching for a check-only directive stream.
pub mod llvm;
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    Invalid,
    Missing,
    Forbidden,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub kind: Kind,
    /// One-based source line. Empty input points at line one.
    pub line: usize,
    /// UTF-8 byte offsets in the directive stream, excluding line endings.
    pub span: Range<usize>,
    /// Searched byte interval for a missing or forbidden literal.
    pub search: Option<Range<usize>>,
}

/// Each nonblank line must start with "# CHECK: ". Horizontal padding is ignored.
/// Validate the entire stream before attempting any matches.
pub fn check(checks: &str, actual: &str) -> Result<(), Failure> {
    check_with(Profile::Trimmed, checks, actual)
}

/// Syntax and directives accepted by the matcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Require one separator space and trim horizontal padding.
    Trimmed,
    /// Remove at most one separator space. Keep all other whitespace.
    SiliconCraftLiteral,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Check,
    Next,
    Not,
    Dag,
}

struct Pattern<'a> {
    op: Op,
    line: usize,
    span: Range<usize>,
    text: &'a str,
}

impl Pattern<'_> {
    fn failure(&self, kind: Kind, search: Range<usize>) -> Failure {
        Failure {
            kind,
            line: self.line,
            span: self.span.clone(),
            search: Some(search),
        }
    }
}

/// Parse all checks before evaluating them. The SiliconCraft profile accepts
/// CHECK-NEXT, CHECK-NOT and CHECK-DAG in addition to CHECK.
pub fn check_with(profile: Profile, checks: &str, actual: &str) -> Result<(), Failure> {
    let mut offset = 0;
    let mut patterns = Vec::new();
    let mut have_positive = false;
    for (i, raw) in checks.split_inclusive('\n').enumerate() {
        let line = match profile {
            Profile::Trimmed => raw.trim_end_matches(['\n', '\r']),
            Profile::SiliconCraftLiteral => raw.lines().next().unwrap_or_default(),
        };
        let start = offset;
        offset += raw.len();
        if line.trim().is_empty() {
            continue;
        }
        let invalid = || Failure {
            kind: Kind::Invalid,
            line: i + 1,
            span: start..start + line.len(),
            search: None,
        };
        let (keyword, body) = line.split_once(':').ok_or_else(invalid)?;
        let op = match (profile, keyword) {
            (_, "# CHECK") => Op::Check,
            (Profile::SiliconCraftLiteral, "# CHECK-NEXT") if have_positive => Op::Next,
            (Profile::SiliconCraftLiteral, "# CHECK-DAG") => Op::Dag,
            (Profile::SiliconCraftLiteral, "# CHECK-NOT") => Op::Not,
            _ => return Err(invalid()),
        };
        have_positive |= op != Op::Not;
        let rest = match profile {
            Profile::Trimmed => body
                .strip_prefix(' ')
                .ok_or_else(invalid)?
                .trim_start_matches([' ', '\t']),
            Profile::SiliconCraftLiteral => body.strip_prefix(' ').unwrap_or(body),
        };
        let literal = match profile {
            Profile::Trimmed => rest.trim_end_matches([' ', '\t']),
            Profile::SiliconCraftLiteral => rest,
        };
        if literal.is_empty() && op != Op::Next {
            return Err(invalid());
        }
        let pos = start + line.len() - rest.len();
        patterns.push(Pattern {
            op,
            line: i + 1,
            span: pos..pos + literal.len(),
            text: literal,
        });
    }
    if patterns.is_empty() {
        return Err(Failure {
            kind: Kind::Invalid,
            line: 1,
            span: 0..0,
            search: None,
        });
    }
    let mut cursor = 0;
    let mut pending = Vec::new();
    let mut stream = patterns.iter().peekable();
    while let Some(p) = stream.next() {
        let hit = match p.op {
            Op::Not => {
                pending.push(p);
                continue;
            }
            Op::Next => next_line(p, actual, cursor)?,
            Op::Check => find(profile, p, actual, cursor, &[])?,
            Op::Dag => {
                let mut taken = Vec::new();
                let mut group = actual.len()..cursor;
                let mut member = p;
                loop {
                    let candidate = find(profile, member, actual, cursor, &taken)?;
                    taken.push(candidate.start);
                    group.start = group.start.min(candidate.start);
                    group.end = group.end.max(candidate.end);
                    let Some(next) = stream.next_if(|n| n.op == Op::Dag) else {
                        break;
                    };
                    member = next;
                }
                group
            }
        };
        forbid(&pending, actual, cursor..hit.start)?;
        pending.clear();
        cursor = hit.end;
    }
    forbid(&pending, actual, cursor..actual.len())
}

// A group reserves match starts, allowing overlaps at distinct positions.
// The reference advances one byte after a collision. If that splits a UTF-8
// scalar, its search resumes on the following line.
fn find(
    profile: Profile,
    p: &Pattern<'_>,
    actual: &str,
    cursor: usize,
    taken: &[usize],
) -> Result<Range<usize>, Failure> {
    let mut from = cursor;
    while let Some(offset) = actual[from..].find(p.text) {
        let start = from + offset;
        let end = start + p.text.len();
        if taken.contains(&start) {
            from = start + 1;
            if !actual.is_char_boundary(from) {
                let Some(newline) = actual[start..].find('\n') else {
                    break;
                };
                from = start + newline + 1;
            }
        } else if profile == Profile::SiliconCraftLiteral
            && p.text.ends_with('\r')
            && actual[end..].starts_with('\n')
        {
            from = end + 1;
        } else {
            return Ok(start..end);
        }
    }
    Err(p.failure(Kind::Missing, cursor..actual.len()))
}

fn next_line(p: &Pattern<'_>, actual: &str, cursor: usize) -> Result<Range<usize>, Failure> {
    let eof = actual.len();
    let Some(start) = actual[cursor..].find('\n').map(|i| cursor + i + 1) else {
        return Err(p.failure(Kind::Missing, eof..eof));
    };
    let Some(line) = actual[start..].lines().next() else {
        return Err(p.failure(Kind::Missing, eof..eof));
    };
    if let Some(i) = line.find(p.text)
        && (!p.text.is_empty() || line.is_empty())
    {
        return Ok(start + i..start + i + p.text.len());
    }
    Err(p.failure(Kind::Missing, start..start + line.len()))
}

fn forbid(pending: &[&Pattern<'_>], actual: &str, region: Range<usize>) -> Result<(), Failure> {
    for p in pending {
        if actual[region.clone()]
            .lines()
            .any(|line| line.contains(p.text))
        {
            return Err(p.failure(Kind::Forbidden, region));
        }
    }
    Ok(())
}
