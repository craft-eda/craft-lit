//! Ordered literal matching for a check-only directive stream.
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    Invalid,
    Missing,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub kind: Kind,
    /// One-based source line. Empty input points at line one.
    pub line: usize,
    /// UTF-8 byte offsets in the directive stream, excluding line endings.
    pub span: Range<usize>,
    /// Remaining search interval in the actual text for a missing literal.
    pub search: Option<Range<usize>>,
}

/// Each nonblank line must start with "# CHECK: ". Horizontal padding is ignored.
/// Validate the entire stream before attempting any matches.
pub fn check(checks: &str, actual: &str) -> Result<(), Failure> {
    check_with(Profile::Trimmed, checks, actual)
}

/// Syntax for ordered CHECK literals. No profile supports other directives yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Require one separator space and trim horizontal padding.
    Trimmed,
    /// Remove at most one separator space. Keep all other whitespace.
    SiliconCraftLiteral,
}

pub fn check_with(profile: Profile, checks: &str, actual: &str) -> Result<(), Failure> {
    let mut offset = 0;
    let mut patterns = Vec::new();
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
        let body = line.strip_prefix("# CHECK:").ok_or_else(invalid)?;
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
        if literal.is_empty() {
            return Err(invalid());
        }
        let pos = start + line.len() - rest.len();
        patterns.push((i + 1, pos..pos + literal.len(), literal));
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
    for (line, span, literal) in patterns {
        let remaining = &actual[cursor..];
        // A bare carriage return can be a literal, but CRLF is a line ending.
        let found = if profile == Profile::SiliconCraftLiteral && literal.ends_with('\r') {
            remaining.match_indices(literal).find_map(|(start, _)| {
                (!remaining[start + literal.len()..].starts_with('\n')).then_some(start)
            })
        } else {
            remaining.find(literal)
        }
        .ok_or(Failure {
            kind: Kind::Missing,
            line,
            span,
            search: Some(cursor..actual.len()),
        })?;
        cursor += found + literal.len();
    }
    Ok(())
}
