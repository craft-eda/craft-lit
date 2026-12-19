//! Ordered literal matching for a check-only directive stream (CL0.1).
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
    let mut offset = 0;
    let mut patterns = Vec::new();
    for (i, raw) in checks.split_inclusive('\n').enumerate() {
        let line = raw.trim_end_matches(['\n', '\r']);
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
        let rest = line.strip_prefix("# CHECK: ").ok_or_else(invalid)?;
        let literal = rest.trim_matches([' ', '\t']);
        if literal.is_empty() {
            return Err(invalid());
        }
        let pos = start + line.len() - rest.trim_start_matches([' ', '\t']).len();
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
        let found = actual[cursor..].find(literal).ok_or(Failure {
            kind: Kind::Missing,
            line,
            span,
            search: Some(cursor..actual.len()),
        })?;
        cursor += found + literal.len();
    }
    Ok(())
}
