//! Portable fixture runner for a single explicitly registered tool and action.
mod process;
use craft_filecheck::llvm::Checks;
use std::path::Path;

#[derive(Clone, Copy)]
pub enum Tool<'a> {
    Native(fn(&str) -> Output),
    External(&'a Path),
}

pub struct Output {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

struct Plan {
    negative: bool,
    merge: bool,
    checks: Checks,
    directives: String,
}

fn parse(name: &str, action: Option<&str>, input: &str) -> Result<Plan, String> {
    let mut checks = String::new();
    let mut runs = None;
    for (i, line) in input.lines().enumerate() {
        // lines() has already removed CRLF. Any remaining CR can hide a directive.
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
        if let Some(run) = text.strip_prefix("RUN:") {
            let unsupported = || {
                format!(
                    "line {}: expected one RUN for the registered command followed by %s | FileCheck %s",
                    i + 1
                )
            };
            if runs.is_some() {
                return Err(unsupported());
            }
            let mut words = run.split_ascii_whitespace().peekable();
            let negative = words.next_if_eq(&"not").is_some();
            if words.next() != Some(name)
                || action.is_some_and(|a| words.next() != Some(a))
                || words.next() != Some("%s")
            {
                return Err(unsupported());
            }
            let merge = words.next_if_eq(&"2>&1").is_some();
            if !words.eq(["|", "FileCheck", "%s"]) {
                return Err(unsupported());
            }
            runs = Some((negative, merge));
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
    let (negative, merge) = runs.ok_or("missing RUN")?;
    if checks.trim().is_empty() {
        return Err("missing CHECK".into());
    }
    Ok(Plan {
        negative,
        merge,
        checks: Checks::parse(&checks)
            .map_err(|e| format!("line {}: invalid or unsupported check", e.line))?,
        directives: checks,
    })
}

/// Run one source fixture. Register a name or name:action, e.g. downto:lex.
/// Only status 1 represents an ordinary rejection. No shell is involved.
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
    let output = match tool {
        Tool::Native(callback) => {
            std::panic::catch_unwind(|| callback(input)).map_err(|_| "tool panicked")?
        }
        Tool::External(path) => process::invoke(path, action, input, plan.merge)
            .map_err(|e| format!("tool failure: {e}"))?,
    };
    if output.stdout.len() > process::LIMIT
        || output.stderr.len() > process::LIMIT
        || (plan.merge && output.stdout.len() + output.stderr.len() > process::LIMIT)
    {
        return Err("output limit exceeded".into());
    }
    if output.status != i32::from(plan.negative) {
        return Err(format!(
            "unexpected exit {}: {}{}",
            output.status, output.stdout, output.stderr
        ));
    }
    let mut actual = output.stdout;
    if plan.merge {
        actual.push_str(&output.stderr)
    }
    plan.checks.verify(&actual).map_err(|e| {
        format!(
            "line {}: {:?} literal {:?}",
            e.line, e.kind, &plan.directives[e.span]
        )
    })
}
