//! Repository tooling. Run `cargo xtask <command>` from anywhere in the workspace.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Write};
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
    let requirements = requirements(&spec)?;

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

    let index = || read(&root.join("docs/examples.tsv"));
    render(&requirements, &names, index, &mut io::stdout().lock())
}

/// Write the summary. The table head is written before the index is read, so a
/// missing or unreadable index still leaves the head on stdout.
fn render(
    requirements: &BTreeSet<&str>,
    names: &BTreeSet<&str>,
    index: impl FnOnce() -> Result<String, String>,
    out: &mut impl Write,
) -> Result<(), String> {
    let mut emit = |text: &str| writeln!(out, "{text}").map_err(|e| format!("write: {e}"));
    emit("## Indexed examples\n\n| Requirement | Rust test |\n|---|---|")?;
    let index = index()?;
    let mut mapped = BTreeSet::new();
    for (number, line) in strict_lines("docs/examples.tsv", &index)? {
        let [requirement, name] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(format!(
                "Expected two tab-separated fields in {}",
                py_repr(line)
            ));
        };
        if id_shape(requirement) == IdShape::NonAsciiDigits {
            return Err(format!(
                "docs/examples.tsv line {number}: requirement ID {} must use ASCII digits",
                py_repr(requirement)
            ));
        }
        if !requirements.contains(requirement) || !names.contains(name) {
            return Err(format!("Unknown requirement or test in {}", py_repr(line)));
        }
        mapped.insert(requirement);
        emit(&format!("| {requirement} | `{name}` |"))?;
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
    emit(&format!(
        "\nRequirements without indexed examples: {missing}"
    ))?;
    emit("\nAn index entry indicates an example exists. It does not establish conformance.")
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Split into numbered lines. Lines end with LF or CRLF only; any other line
/// separator (a lone CR, VT, FF, FS, GS, RS, NEL, U+2028 or U+2029) is an error.
fn strict_lines<'a>(file: &str, text: &'a str) -> Result<Vec<(usize, &'a str)>, String> {
    let separator = |c: char| {
        matches!(
            c,
            '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    };
    let mut lines = Vec::new();
    for (i, raw) in text.split_inclusive('\n').enumerate() {
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let line = line
            .strip_suffix("\r")
            .filter(|_| raw.ends_with('\n'))
            .unwrap_or(line);
        if let Some(c) = line.chars().find(|&c| separator(c)) {
            return Err(format!(
                "{file} line {}: line separator U+{:04X} is not allowed; lines end with LF or CRLF",
                i + 1,
                c as u32
            ));
        }
        lines.push((i + 1, line));
    }
    Ok(lines)
}

/// Requirement IDs from `## ID title` headings of the spec.
fn requirements(spec: &str) -> Result<BTreeSet<&str>, String> {
    let mut ids = BTreeSet::new();
    for (number, line) in strict_lines("docs/spec.md", spec)? {
        let Some((id, _)) = line
            .strip_prefix("## ")
            .and_then(|rest| rest.split_once(' '))
        else {
            continue;
        };
        match id_shape(id) {
            IdShape::Valid => {
                ids.insert(id);
            }
            IdShape::NonAsciiDigits => {
                return Err(format!(
                    "docs/spec.md line {number}: requirement ID {} must use ASCII digits",
                    py_repr(id)
                ));
            }
            IdShape::Other => {}
        }
    }
    Ok(ids)
}

#[derive(Debug, PartialEq)]
enum IdShape {
    /// `[A-Z]+-[0-9]+` with ASCII digits.
    Valid,
    /// `[A-Z]+-` followed by numeric characters, at least one of them non-ASCII.
    NonAsciiDigits,
    Other,
}

fn id_shape(id: &str) -> IdShape {
    let Some((prefix, number)) = id.split_once('-') else {
        return IdShape::Other;
    };
    if prefix.is_empty() || !prefix.bytes().all(|b| b.is_ascii_uppercase()) || number.is_empty() {
        return IdShape::Other;
    }
    if number.bytes().all(|b| b.is_ascii_digit()) {
        IdShape::Valid
    } else if number.chars().all(char::is_numeric) {
        IdShape::NonAsciiDigits
    } else {
        IdShape::Other
    }
}

/// Quote like Python's `repr(str)` for diagnostics.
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

    const HEAD: &str = "## Indexed examples\n\n| Requirement | Rust test |\n|---|---|\n";

    fn run(index: Result<&str, &str>) -> (String, Result<(), String>) {
        let requirements = BTreeSet::from(["CL-01", "CL-02"]);
        let names = BTreeSet::from(["ordered"]);
        let mut out = Vec::new();
        let result = render(
            &requirements,
            &names,
            || index.map(str::to_owned).map_err(str::to_owned),
            &mut out,
        );
        (String::from_utf8(out).unwrap(), result)
    }

    #[test]
    fn requirement_headings() {
        let spec = "## Purpose\n## CL-01 • A\n### CL2.1 x\n## cl-02 x\n## CL-1a x\n## CL-03\n";
        assert_eq!(requirements(spec), Ok(BTreeSet::from(["CL-01"])));
    }

    #[test]
    fn summary() {
        let (out, result) = run(Ok("CL-01\tordered\r\n"));
        assert_eq!(result, Ok(()));
        assert_eq!(
            out,
            format!(
                "{HEAD}| CL-01 | `ordered` |\n\nRequirements without indexed examples: CL-02\n\n\
                 An index entry indicates an example exists. It does not establish conformance.\n"
            )
        );
    }

    #[test]
    fn unreadable_index_keeps_table_head() {
        let (out, result) = run(Err("cannot read docs/examples.tsv: missing"));
        assert_eq!(out, HEAD);
        assert_eq!(
            result,
            Err("cannot read docs/examples.tsv: missing".to_owned())
        );
    }

    #[test]
    fn lone_cr_is_rejected() {
        let expected = Err(
            "docs/examples.tsv line 1: line separator U+000D is not allowed; \
                            lines end with LF or CRLF"
                .to_owned(),
        );
        let (out, result) = run(Ok("CL-01\tordered\rCL-01\tordered\n"));
        assert_eq!(out, HEAD);
        assert_eq!(result, expected);
        // A trailing CR without LF is a lone CR too.
        assert_eq!(run(Ok("CL-01\tordered\r")).1, expected);
    }

    #[test]
    fn other_separators_are_rejected() {
        for separator in ['\x0c', '\u{2028}'] {
            let (_, result) = run(Ok(&format!("CL-01\tordered{separator}x\n")));
            assert!(
                result.unwrap_err().contains("line separator"),
                "{separator:?}"
            );
        }
        let spec = "## CL-01 a\r## CL-02 b\n";
        assert!(
            requirements(spec)
                .unwrap_err()
                .starts_with("docs/spec.md line 1:")
        );
    }

    #[test]
    fn non_ascii_digits_are_rejected() {
        // U+0661 ARABIC-INDIC DIGIT ONE.
        let (_, result) = run(Ok("CL-0\u{661}\tordered\n"));
        assert_eq!(
            result,
            Err(
                "docs/examples.tsv line 1: requirement ID 'CL-0\u{661}' must use ASCII digits"
                    .to_owned()
            )
        );
        assert_eq!(
            requirements("## CL-0\u{661} title\n"),
            Err(
                "docs/spec.md line 1: requirement ID 'CL-0\u{661}' must use ASCII digits"
                    .to_owned()
            )
        );
    }

    #[test]
    fn empty_index() {
        let (out, result) = run(Ok(""));
        assert_eq!(out, HEAD);
        assert_eq!(result, Err("No examples indexed".to_owned()));
    }

    #[test]
    fn python_quoting() {
        assert_eq!(py_repr("CL-01\tx"), "'CL-01\\tx'");
        assert_eq!(py_repr("it's"), "\"it's\"");
        assert_eq!(py_repr("'\""), "'\\'\"'");
    }
}
