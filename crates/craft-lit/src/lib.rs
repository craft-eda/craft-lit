//! Portable fixture runner for a single explicitly registered tool and action.
mod process;
use craft_filecheck::llvm::Checks;
use std::{collections::BTreeMap, ops::Range, path::Path};

#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum Tool<'a> {
    /// Receives the fixture text. Accepts only `%s` as the tool argument and
    /// no split files.
    Native(fn(&str) -> Output),
    /// Receives the same arguments and working-directory files as an
    /// external tool.
    NativeInvocation(fn(&Invocation) -> Output),
    External(&'a Path),
}

pub struct Output {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

/// What a tool sees: argv after the program name and its working directory.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Invocation {
    /// The registered action, if any, followed by the RUN arguments after
    /// substitution.
    pub args: Vec<String>,
    /// Every staged file by relative path with `/` separators, including
    /// the whole fixture as `input.vhd`.
    pub files: BTreeMap<String, String>,
}

impl Invocation {
    pub fn file(&self, name: &str) -> Option<&str> {
        self.files.get(name).map(String::as_str)
    }

    /// The whole fixture text, staged as `input.vhd`.
    pub fn input(&self) -> &str {
        &self.files[INPUT]
    }
}

/// Name of the staged whole fixture and the expansion of `%s`.
const INPUT: &str = "input.vhd";
const MAX_ARGS: usize = 32;
const MAX_TOKEN: usize = 256;
const MAX_PARTS: usize = 64;
const MAX_NAME: usize = 128;
const MAX_DEPTH: usize = 8;

struct Plan {
    /// The sole argument is a literal `%s`, the shape Tool::Native accepts.
    legacy: bool,
    status: i32,
    merge: bool,
    allow_empty: bool,
    args: Vec<String>,
    parts: Vec<(String, Range<usize>)>,
    checks: Checks,
    directives: String,
}

fn exit_status(word: &str) -> Option<i32> {
    if word.starts_with('0') || !word.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    word.parse().ok().filter(|n| (1..=255).contains(n))
}

/// Expand `%s`. Reject anything a shell might interpret and any absolute or
/// parent path, so a token cannot name a file outside the working directory.
fn token(word: &str) -> Option<String> {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"._,:=+@/-".contains(&b);
    let expanded = word.replace("%s", INPUT);
    let absolute = expanded
        .split(['=', ',', ':', '+', '@'])
        .any(|segment| segment.starts_with('/'));
    (expanded.len() <= MAX_TOKEN
        && expanded.bytes().all(safe)
        && !expanded.contains("..")
        && !absolute)
        .then_some(expanded)
}

fn part_name(name: &str) -> bool {
    let segments: Vec<_> = name.split('/').collect();
    name.len() <= MAX_NAME
        && segments.len() <= MAX_DEPTH
        && segments.iter().all(|s| {
            s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                && !s.ends_with('.')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        })
}

// Two names collide if they are equal, or one is a directory of the other, on
// a case-insensitive file system.
fn collides(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    a == b || b.starts_with(&format!("{a}/")) || a.starts_with(&format!("{b}/"))
}

fn parse(name: &str, action: Option<&str>, input: &str) -> Result<Plan, String> {
    let mut checks = String::new();
    let mut runs = None;
    let mut parts: Vec<(String, Range<usize>)> = Vec::new();
    let mut offset = 0;
    for (i, raw) in input.split_inclusive('\n').enumerate() {
        let start = offset;
        offset += raw.len();
        // Only CRLF ends a line. Any other CR, even at end of input, is kept
        // and rejected below because it can hide a directive.
        let line = raw
            .strip_suffix('\n')
            .map_or(raw, |l| l.strip_suffix('\r').unwrap_or(l));
        if line.contains('\r') {
            return Err(format!("line {}: bare carriage return in fixture", i + 1));
        }
        if i > 0 {
            checks.push('\n');
        }
        let Some(comment) = ["--", "//", "#", ";"]
            .iter()
            .find_map(|mark| line.trim_start().strip_prefix(mark))
        else {
            continue;
        };
        let text = comment.trim_start();
        if let Some(file) = text.strip_prefix("FILE:") {
            let file = file.trim_matches([' ', '\t']);
            let error = |reason: &str| format!("line {}: {reason} {file:?}", i + 1);
            if !part_name(file) || collides(file, INPUT) {
                return Err(error("invalid split-file name"));
            }
            if parts.iter().any(|(other, _)| collides(file, other)) {
                return Err(error("duplicate or conflicting split-file name"));
            }
            if parts.len() == MAX_PARTS {
                return Err(error("more than 64 split files at"));
            }
            if let Some((_, range)) = parts.last_mut() {
                range.end = start;
            }
            parts.push((file.to_owned(), offset..input.len()));
        } else if let Some(run) = text.strip_prefix("RUN:") {
            let unsupported = || {
                format!(
                    "line {}: expected one RUN of the form [not [--status N]] TOOL [ACTION] \
                     [ARG...] [2>&1] | FileCheck [--allow-empty] %s",
                    i + 1
                )
            };
            if runs.is_some() {
                return Err(unsupported());
            }
            let mut words = run.split_ascii_whitespace().peekable();
            let mut status = 0;
            if words.next_if_eq(&"not").is_some() {
                status = 1;
                if words.next_if_eq(&"--status").is_some() {
                    status = words.next().and_then(exit_status).ok_or_else(unsupported)?;
                }
            }
            if words.next() != Some(name) || action.is_some_and(|a| words.next() != Some(a)) {
                return Err(unsupported());
            }
            let mut args = Vec::new();
            let mut written = Vec::new();
            let mut merge = false;
            loop {
                match words.next() {
                    Some("|") => break,
                    Some("2>&1") if words.peek() == Some(&"|") => merge = true,
                    Some(word) if args.len() < MAX_ARGS => {
                        written.push(word);
                        args.push(token(word).ok_or_else(|| {
                            format!("line {}: unsupported RUN argument {word:?}", i + 1)
                        })?)
                    }
                    _ => return Err(unsupported()),
                }
            }
            if words.next() != Some("FileCheck") {
                return Err(unsupported());
            }
            let allow_empty = words.next_if_eq(&"--allow-empty").is_some();
            if !words.eq(["%s"]) {
                return Err(unsupported());
            }
            runs = Some((written == ["%s"], status, merge, allow_empty, args));
        } else if text.starts_with("CHECK:") || text.starts_with("CHECK-") {
            checks.push_str(text);
        } else if ["RUN", "CHECK"].iter().any(|keyword| {
            text.strip_prefix(keyword)
                .is_some_and(|suffix| !suffix.starts_with(char::is_alphanumeric))
        }) || text.split_once(':').is_some_and(|(key, _)| {
            !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
        }) {
            return Err(format!("line {}: unsupported directive", i + 1));
        }
    }
    if parts.iter().map(|(_, range)| range.len()).sum::<usize>() > process::LIMIT {
        return Err("split files exceed 1 MiB in total".into());
    }
    let (legacy, status, merge, allow_empty, args) = runs.ok_or("missing RUN")?;
    if checks.trim().is_empty() {
        return Err("missing CHECK".into());
    }
    Ok(Plan {
        legacy,
        status,
        merge,
        allow_empty,
        args,
        parts,
        checks: Checks::parse(&checks)
            .map_err(|e| format!("line {}: invalid or unsupported check", e.line))?,
        directives: checks,
    })
}

/// Run one source fixture. Register a name or name:action, e.g. downto:lex.
/// `not` expects status 1 and `not --status N` status N. No shell is involved.
pub fn run(registration: &str, tool: Tool<'_>, input: &str) -> Result<(), String> {
    let (name, action) = registration
        .split_once(':')
        .map_or((registration, None), |(n, a)| (n, Some(a)));
    for word in std::iter::once(name).chain(action) {
        if !word.starts_with(|c: char| c.is_ascii_alphabetic())
            || !word
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err("invalid registration".into());
        }
    }
    let plan = parse(name, action, input)?;
    let args: Vec<String> = action
        .map(str::to_owned)
        .into_iter()
        .chain(plan.args.iter().cloned())
        .collect();
    let mut files = BTreeMap::from([(INPUT.to_owned(), input.to_owned())]);
    for (part, range) in &plan.parts {
        files.insert(part.clone(), input[range.clone()].to_owned());
    }
    let output = match tool {
        Tool::Native(callback) => {
            if !plan.legacy || !plan.parts.is_empty() {
                return Err("Tool::Native receives only the fixture text. \
                     Use Tool::NativeInvocation for arguments or split files"
                    .into());
            }
            std::panic::catch_unwind(|| callback(input)).map_err(|_| "tool panicked")?
        }
        Tool::NativeInvocation(callback) => {
            let invocation = Invocation { args, files };
            std::panic::catch_unwind(|| callback(&invocation)).map_err(|_| "tool panicked")?
        }
        Tool::External(path) => process::invoke(path, &args, &files, plan.merge)
            .map_err(|e| format!("tool failure: {e}"))?,
    };
    if output.stdout.len() > process::LIMIT
        || output.stderr.len() > process::LIMIT
        || (plan.merge && output.stdout.len() + output.stderr.len() > process::LIMIT)
    {
        return Err("output limit exceeded".into());
    }
    if output.status != plan.status {
        return Err(format!(
            "unexpected exit {}: {}{}",
            output.status, output.stdout, output.stderr
        ));
    }
    let mut actual = output.stdout;
    if plan.merge {
        actual.push_str(&output.stderr)
    }
    let verdict = if plan.allow_empty {
        plan.checks.verify_allowing_empty(&actual)
    } else {
        plan.checks.verify(&actual)
    };
    verdict.map_err(|e| {
        format!(
            "line {}: {:?} literal {:?}",
            e.line, e.kind, &plan.directives[e.span]
        )
    })
}
