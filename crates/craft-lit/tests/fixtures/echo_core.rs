// Shared by the external echo probe and its in-process twin in tests/split.rs,
// so both execution modes must observe the same arguments and files.
// None requests an abnormal termination.
#[allow(dead_code)]
pub fn render(args: &[String], files: &[(String, String)]) -> Option<(i32, String, String)> {
    let mut status = 0;
    let mut quiet = false;
    let mut stderr = String::new();
    for arg in args {
        if arg == "--abort" {
            return None;
        }
        quiet |= arg == "--quiet";
        if let Some(code) = arg.strip_prefix("--exit=") {
            status = code.parse().unwrap();
        }
        if let Some(text) = arg.strip_prefix("--stderr=") {
            stderr.push_str(text);
            stderr.push('\n');
        }
    }
    let mut stdout = String::new();
    if !quiet {
        stdout.push_str("args:");
        for arg in args {
            stdout.push(' ');
            stdout.push_str(arg);
        }
        stdout.push('\n');
        for (name, text) in files {
            stdout.push_str(&format!(
                "== {name} {} bytes {} lines",
                text.len(),
                text.lines().count()
            ));
            // The whole fixture contains the checks themselves. Echoing its
            // lines would let a CHECK match its own text.
            if name != "input.vhd" {
                let first = text.lines().next().unwrap_or_default();
                let last = text.lines().last().unwrap_or_default();
                stdout.push_str(&format!(" [{first}] [{last}]"));
            }
            stdout.push('\n');
        }
    }
    Some((status, stdout, stderr))
}
