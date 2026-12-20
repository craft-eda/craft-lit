//! FileCheck's default whitespace mode for an ordered subset of checks.
mod pattern;
use super::{Failure, Kind};
use pattern::{Pattern, Values};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Check,
    Next,
    Same,
    Not,
}

struct Directive {
    op: Op,
    line: usize,
    span: Range<usize>,
    pattern: Pattern,
}
impl Directive {
    fn fail(&self, kind: Kind, search: Option<Range<usize>>) -> Failure {
        Failure {
            kind,
            line: self.line,
            span: self.span.clone(),
            search,
        }
    }
}

/// Validated checks, independent of the SiliconCraft profile.
pub struct Checks(Vec<Directive>);

impl Checks {
    /// Accept one bare directive per line. Keep blank lines for source locations.
    pub fn parse(checks: &str) -> Result<Self, Failure> {
        let mut patterns = Vec::new();
        let mut offset = 0;
        let mut positive = false;
        let mut known = std::collections::BTreeSet::new();
        for (i, raw) in checks.split_inclusive('\n').enumerate() {
            let start = offset;
            offset += raw.len();
            let line = raw.lines().next().unwrap_or_default();
            let invalid = || Failure {
                kind: Kind::Invalid,
                line: i + 1,
                span: start..start + line.len(),
                search: None,
            };
            if line.contains('\r') {
                return Err(invalid());
            }
            if line.trim().is_empty() {
                continue;
            }
            let (key, rest) = line.split_once(':').ok_or_else(invalid)?;
            let op = match key {
                "CHECK" => Op::Check,
                "CHECK-NOT" => Op::Not,
                "CHECK-NEXT" if positive => Op::Next,
                "CHECK-SAME" if positive => Op::Same,
                _ => return Err(invalid()),
            };
            positive |= op != Op::Not;
            let body = rest.trim_start_matches([' ', '\t']);
            let text = body.trim_end_matches([' ', '\t']);
            if text.is_empty() {
                return Err(invalid());
            }
            let pos = start + line.len() - body.len();
            patterns.push(Directive {
                op,
                line: i + 1,
                span: pos..pos + text.len(),
                pattern: Pattern::parse(&normalize(text, |_| {}), &mut known, op != Op::Not)
                    .ok_or_else(invalid)?,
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
        Ok(Self(patterns))
    }

    /// Search greedily. NEXT and SAME constrain the first hit, even when a later
    /// candidate would have satisfied the line requirement.
    /// Empty output is an error, as in FileCheck without --allow-empty.
    pub fn verify(&self, actual: &str) -> Result<(), Failure> {
        if actual.is_empty() {
            return Err(self.0[0].fail(Kind::Invalid, None));
        }
        self.verify_allowing_empty(actual)
    }

    /// FileCheck --allow-empty. An empty output satisfies only NOT directives.
    pub fn verify_allowing_empty(&self, actual: &str) -> Result<(), Failure> {
        let mut offsets = Vec::with_capacity(actual.len() + 1);
        let normalized = normalize(actual, |byte| offsets.push(byte));
        offsets.push(actual.len());
        let mut cursor = 0;
        let mut pending = Vec::new();
        let mut values = Values::new();
        for p in &self.0 {
            if p.op == Op::Not {
                pending.push(p);
                continue;
            }
            let missing = || p.fail(Kind::Missing, Some(offsets[cursor]..actual.len()));
            let (lo, hi) = p
                .pattern
                .search(&normalized[cursor..], &mut values)
                .map_err(|_| p.fail(Kind::Invalid, None))?
                .ok_or_else(missing)?;
            let start = cursor + lo;
            let region = &normalized[cursor..start];
            let expected = match p.op {
                Op::Same => Some(0),
                Op::Next => Some(1),
                _ => None,
            };
            if expected.is_some_and(|n| region.matches('\n').count() != n) {
                return Err(missing());
            }
            reject(
                &pending,
                &mut values,
                region,
                offsets[cursor]..offsets[start],
            )?;
            pending.clear();
            cursor += hi;
        }
        reject(
            &pending,
            &mut values,
            &normalized[cursor..],
            offsets[cursor]..actual.len(),
        )
    }
}

fn reject(
    pending: &[&Directive],
    values: &mut Values,
    region: &str,
    original: Range<usize>,
) -> Result<(), Failure> {
    for p in pending {
        if p.pattern
            .search(region, values)
            .map_err(|_| p.fail(Kind::Invalid, None))?
            .is_some()
        {
            return Err(p.fail(Kind::Forbidden, Some(original)));
        }
    }
    Ok(())
}

// Record each surviving byte's original index so diagnostics survive whitespace folding.
fn normalize(text: &str, mut record: impl FnMut(usize)) -> String {
    let mut result = String::with_capacity(text.len());
    // FileCheck canonicalizes CRLF to LF before it counts adjacent
    // opposite line breaks as one. In particular CR CR LF counts once.
    let mut chars = text
        .char_indices()
        .filter(|&(start, ch)| ch != '\r' || !text[start + 1..].starts_with('\n'))
        .peekable();
    while let Some((start, ch)) = chars.next() {
        let value = match ch {
            ' ' | '\t' => {
                while chars.next_if(|(_, c)| matches!(c, ' ' | '\t')).is_some() {}
                ' '
            }
            '\n' | '\r' => {
                chars.next_if(|(_, c)| matches!(c, '\n' | '\r') && *c != ch);
                '\n'
            }
            _ => ch,
        };
        for i in 0..value.len_utf8() {
            record(start + i)
        }
        result.push(value);
    }
    result
}
