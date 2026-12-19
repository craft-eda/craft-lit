//! Small common grammar shared by POSIX ERE and Rust regex.
//! No alternation, nullable fragments, nested repetition or user groups.
use regex::{Regex, RegexBuilder};
use std::collections::{BTreeMap, BTreeSet};

pub type Values = BTreeMap<String, String>;
const MAX_SOURCE: usize = 4096;
const MAX_EXPANDED: usize = 16384;

pub enum Pattern {
    Fixed(String),
    Dynamic(Vec<Part>),
}
pub enum Part {
    Expr(String),
    Ref(String),
}

fn name_ok(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

// A trailing literal ']' must not be consumed as part of a capture,
// even when a character class is adjacent to the closing delimiter.
fn binding_end(tail: &str) -> Option<usize> {
    let mut in_class = false;
    for (i, c) in tail.char_indices() {
        match c {
            '[' if !in_class => in_class = true,
            ']' if in_class => in_class = false,
            ']' if tail[i..].starts_with("]]") => return Some(i),
            '[' | ']' => return None,
            _ => {}
        }
    }
    None
}

fn fragment(text: &str) -> Option<()> {
    let mut chars = text.chars().peekable();
    let mut required = false;
    while let Some(c) = chars.next() {
        match c {
            '[' => {
                let mut first = true;
                let mut can_start_range = false;
                loop {
                    match chars.next()? {
                        ']' if !first => break,
                        '-' if chars.peek() == Some(&'-') => return None,
                        '-' if first || chars.peek() == Some(&']') => can_start_range = false,
                        '-' if can_start_range => {
                            // Consume the endpoint so a-b-c cannot reuse b.
                            let end = chars.next()?;
                            if !end.is_ascii_alphanumeric() && !"_ .+".contains(end) {
                                return None;
                            }
                            can_start_range = false;
                        }
                        c if c.is_ascii_alphanumeric() || "_. +".contains(c) => {
                            can_start_range = true
                        }
                        _ => return None,
                    }
                    first = false;
                }
            }
            '\\' if ".+*?()|^$".contains(chars.next()?) => {}
            c if c.is_ascii_alphanumeric() || "_- :/".contains(c) => {}
            _ => return None,
        }
        let suffix = chars.next_if(|ch| matches!(ch, '+' | '*' | '?'));
        required |= matches!(suffix, None | Some('+'));
    }
    required.then_some(())
}

impl Pattern {
    pub fn parse(mut text: &str, known: &mut BTreeSet<String>, allow_def: bool) -> Option<Self> {
        if !text.contains("{{") && !text.contains("[[") {
            return Some(Self::Fixed(text.into()));
        }
        if text.len() > MAX_SOURCE {
            return None;
        }
        let mut defs = BTreeSet::new();
        let mut parts = Vec::new();
        while !text.is_empty() {
            if let Some(tail) = text.strip_prefix("{{") {
                let (expr, rest) = tail.split_once("}}")?;
                fragment(expr)?;
                parts.push(Part::Expr(expr.into()));
                text = rest;
            } else if let Some(tail) = text.strip_prefix("[[") {
                let end = binding_end(tail)?;
                let binding = &tail[..end];
                if let Some((name, expr)) = binding.split_once(':') {
                    if !allow_def
                        || !name_ok(name)
                        || known.contains(name)
                        || !defs.insert(name.to_owned())
                    {
                        return None;
                    }
                    fragment(expr)?;
                    parts.push(Part::Expr(format!("(?P<{name}>{expr})")));
                } else {
                    if !known.contains(binding) {
                        return None;
                    }
                    parts.push(Part::Ref(binding.into()));
                }
                text = &tail[end + 2..];
            } else {
                let end = [text.find("{{"), text.find("[[")]
                    .into_iter()
                    .flatten()
                    .min()
                    .unwrap_or(text.len());
                parts.push(Part::Expr(regex::escape(&text[..end])));
                text = &text[end..];
            }
        }
        let result = Self::Dynamic(parts);
        result.compile(None)?;
        known.extend(defs);
        Some(result)
    }

    fn compile(&self, values: Option<&Values>) -> Option<Regex> {
        let Self::Dynamic(parts) = self else {
            return None;
        };
        let mut expr = String::new();
        for part in parts {
            match part {
                Part::Expr(s) => expr.push_str(s),
                Part::Ref(name) => match values {
                    Some(vars) => expr.push_str(&regex::escape(vars.get(name)?)),
                    None => expr.push('x'),
                },
            }
            if expr.len() > MAX_EXPANDED {
                return None;
            }
        }
        RegexBuilder::new(&expr).size_limit(512 * 1024).build().ok()
    }

    pub fn search(&self, input: &str, values: &mut Values) -> Result<Option<(usize, usize)>, ()> {
        if let Self::Fixed(text) = self {
            return Ok(input.find(text).map(|i| (i, i + text.len())));
        }
        let regex = self.compile(Some(values)).ok_or(())?;
        let Some(captures) = regex.captures(input) else {
            return Ok(None);
        };
        for name in regex.capture_names().flatten() {
            let value = &captures[name];
            if value.len() > MAX_SOURCE {
                return Err(());
            }
            values.insert(name.into(), value.into());
        }
        let hit = captures.get(0).ok_or(())?;
        Ok(Some((hit.start(), hit.end())))
    }
}
