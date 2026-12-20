//! Repository tooling. Run `cargo xtask <command>` from anywhere in the workspace.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "usage: cargo xtask report";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["report"] => report(&root()),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_owned()
}

/// Validate the acceptance index and summarize executed Rust integration tests.
fn report(root: &Path) -> Result<(), String> {
    let spec = read(&root.join("docs/spec.md"))?;
    let requirements: BTreeSet<&str> = spec.split('\n').filter_map(requirement).collect();

    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["test", "--workspace", "--locked", "--tests", "--", "--list"])
        .current_dir(root)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot run cargo test: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo test --list failed: {}", output.status));
    }
    let cases = String::from_utf8(output.stdout)
        .map_err(|e| format!("cargo test --list printed invalid UTF-8: {e}"))?;
    let names: BTreeSet<&str> = cases
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .collect();

    let index = read(&root.join("docs/examples.tsv"))?;
    let mut mapped = BTreeSet::new();
    println!("## Indexed examples\n\n| Requirement | Rust test |\n|---|---|");
    for line in index.lines() {
        let [requirement, name] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(format!(
                "Expected two tab-separated fields in {}",
                py_repr(line)
            ));
        };
        if !requirements.contains(requirement) || !names.contains(name) {
            return Err(format!("Unknown requirement or test in {}", py_repr(line)));
        }
        mapped.insert(requirement);
        println!("| {requirement} | `{name}` |");
    }
    if mapped.is_empty() {
        return Err("No examples indexed".to_owned());
    }
    let missing: Vec<&str> = requirements.difference(&mapped).copied().collect();
    let missing = if missing.is_empty() {
        "none".to_owned()
    } else {
        missing.join(", ")
    };
    println!("\nRequirements without indexed examples: {missing}");
    println!("\nAn index entry indicates an example exists. It does not establish conformance.");
    Ok(())
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// The ID of a `## ID title` heading, where ID is `[A-Z]+-[0-9]+`.
fn requirement(line: &str) -> Option<&str> {
    let (id, _) = line.strip_prefix("## ")?.split_once(' ')?;
    let (prefix, number) = id.split_once('-')?;
    let valid = !prefix.is_empty()
        && prefix.bytes().all(|b| b.is_ascii_uppercase())
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit());
    valid.then_some(id)
}

/// Quote like Python's `repr(str)` so diagnostics match the former report script.
fn py_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirement_headings() {
        assert_eq!(requirement("## CL-01 Ordered checks"), Some("CL-01"));
        assert_eq!(requirement("## CL-01"), None);
        assert_eq!(requirement("## cl-01 lower"), None);
        assert_eq!(requirement("## CL-1a x"), None);
        assert_eq!(requirement("### CL-01 x"), None);
        assert_eq!(requirement("## -01 x"), None);
    }

    #[test]
    fn python_quoting() {
        assert_eq!(py_repr("CL-01\tx"), "'CL-01\\tx'");
        assert_eq!(py_repr("it's"), "\"it's\"");
        assert_eq!(py_repr("'\""), "'\\'\"'");
    }
}
