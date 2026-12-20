//! Split-file fixtures, extra arguments, exit status and empty output.
use craft_lit::{Invocation, Output, Tool, run};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};
include!("fixtures/echo_core.rs");

const SPLIT: &str = include_str!("fixtures/split.vhd");
const REG: &str = "downto:elab";

fn echo(invocation: &Invocation) -> Output {
    let files: Vec<_> = invocation
        .files
        .iter()
        .map(|(name, text)| (name.clone(), text.clone()))
        .collect();
    let (status, stdout, stderr) =
        render(&invocation.args, &files).unwrap_or_else(|| panic!("abort requested"));
    Output {
        status,
        stdout,
        stderr,
    }
}

fn sentinel(_: &Invocation) -> Output {
    panic!("dispatched an invalid plan")
}

// Compile the external twin once per test binary.
fn probe() -> &'static Path {
    static PROBE: OnceLock<PathBuf> = OnceLock::new();
    PROBE.get_or_init(|| {
        let dir = Path::new(env!("CARGO_BIN_EXE_craft-lit")).parent().unwrap();
        let exe = std::env::consts::EXE_SUFFIX;
        let tmp = dir.join(format!("echo-probe-{}{exe}", std::process::id()));
        let prog = dir.join(format!("craft-lit-echo-probe{exe}"));
        assert!(
            // Cargo passes its compiler to tests when it knows it. Under rustup
            // the proxy resolves to the same toolchain through RUSTUP_TOOLCHAIN.
            Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
                .args(["--edition=2024", "tests/fixtures/echo.rs", "-o"])
                .arg(&tmp)
                .status()
                .unwrap()
                .success()
        );
        std::fs::rename(&tmp, &prog).unwrap();
        prog
    })
}

fn tools() -> [Tool<'static>; 2] {
    [Tool::NativeInvocation(echo), Tool::External(probe())]
}

fn fixture(run_line: &str, body: &str) -> String {
    format!("-- RUN: {run_line}\n{body}")
}

#[test]
fn split_parts_and_arguments() {
    for tool in tools() {
        run(REG, tool, SPLIT).unwrap();
        run(REG, tool, &SPLIT.replace('\n', "\r\n")).unwrap_err();
        // A failing check inside the second part reports its fixture line.
        let e = run(
            REG,
            tool,
            &SPLIT.replace("CHECK-NOT: error", "CHECK: absentxyz"),
        )
        .unwrap_err();
        assert!(e.starts_with("line 17:"), "{e}");
        let e = run(REG, tool, &SPLIT.replace("9 lines", "8 lines")).unwrap_err();
        assert!(e.starts_with("line 6:"), "{e}");
    }
}

#[test]
fn native_view_is_exact() {
    static SEEN: Mutex<Vec<Invocation>> = Mutex::new(Vec::new());
    fn record(invocation: &Invocation) -> Output {
        SEEN.lock().unwrap().push(invocation.clone());
        Output {
            status: 0,
            stdout: "ok\n".into(),
            stderr: String::new(),
        }
    }
    let text = "// RUN: downto elab %s -q x=%s,a/b.vhd | FileCheck %s\r\n\
                // CHECK: ok\r\n\
                //FILE:a/b.vhd\r\n\
                one\r\n\
                // CHECK-NOT: two\r\n\
                \t// FILE: empty.vhd \r\n\
                # FILE: last.txt\n\
                tail";
    run(REG, Tool::NativeInvocation(record), text).unwrap();
    let seen = SEEN.lock().unwrap().pop().unwrap();
    assert_eq!(
        seen.args,
        ["elab", "input.vhd", "-q", "x=input.vhd,a/b.vhd"]
    );
    let files: Vec<_> = seen
        .files
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        files,
        [
            ("a/b.vhd", "one\r\n// CHECK-NOT: two\r\n"),
            ("empty.vhd", ""),
            ("input.vhd", text),
            ("last.txt", "tail"),
        ]
    );
    assert_eq!(seen.file("last.txt"), Some("tail"));
    assert_eq!(seen.input(), text);
}

#[test]
fn legacy_shape_is_unchanged() {
    static SEEN: Mutex<Vec<Invocation>> = Mutex::new(Vec::new());
    fn record(invocation: &Invocation) -> Output {
        SEEN.lock().unwrap().push(invocation.clone());
        Output {
            status: 1,
            stdout: String::new(),
            stderr: "x\n".into(),
        }
    }
    let text = "-- RUN: not tool %s 2>&1 | FileCheck %s\n-- CHECK: x\n";
    run("tool", Tool::NativeInvocation(record), text).unwrap();
    let seen = SEEN.lock().unwrap().pop().unwrap();
    assert_eq!(seen.args, ["input.vhd"]);
    assert_eq!(seen.files.len(), 1);
    assert_eq!(seen.input(), text);
}

#[test]
fn malicious_part_names() {
    let names = [
        "",
        "../escape.vhd",
        "a/../../escape.vhd",
        "a/../b.vhd",
        "./a.vhd",
        "/etc/passwd",
        "//host/share",
        "a//b.vhd",
        "a/",
        ".hidden",
        "a/.hidden",
        "..",
        "a\\b.vhd",
        "C:x.vhd",
        "a b.vhd",
        "a$b.vhd",
        "a*.vhd",
        "trailing.",
        "é.vhd",
        "input.vhd",
        "INPUT.vhd",
        &"n".repeat(129),
        "a/b/c/d/e/f/g/h/i.vhd",
    ];
    for name in names {
        let text = fixture(
            "downto elab %s | FileCheck %s",
            &format!("-- CHECK: x\n-- FILE: {name}\nbody\n"),
        );
        let e = run(REG, Tool::NativeInvocation(sentinel), &text).unwrap_err();
        assert!(e.starts_with("line 3:"), "{name:?}: {e}");
    }
    for (first, second) in [
        ("a.vhd", "a.vhd"),
        ("a.vhd", "A.VHD"),
        ("lib", "lib/a.vhd"),
        ("lib/a.vhd", "LIB"),
    ] {
        let text = fixture(
            "downto elab %s | FileCheck %s",
            &format!("-- CHECK: x\n-- FILE: {first}\n1\n-- FILE: {second}\n2\n"),
        );
        let e = run(REG, Tool::NativeInvocation(sentinel), &text).unwrap_err();
        assert!(e.starts_with("line 5:"), "{first} {second}: {e}");
    }
    // Names that look like the runner's own capture files are ordinary parts.
    for tool in tools() {
        run(
            REG,
            tool,
            &fixture(
                "downto elab stdout | FileCheck %s",
                "-- CHECK: args: elab stdout\n\
                 -- CHECK: == stderr 2 bytes 1 lines [e] [e]\n\
                 -- CHECK: == stdout 2 bytes 1 lines [o] [o]\n\
                 -- FILE: stdout\no\n-- FILE: stderr\ne\n",
            ),
        )
        .unwrap();
    }
}

#[test]
fn split_bounds() {
    let many = |count: usize| {
        let mut body = String::from("-- CHECK: args\n");
        for i in 0..count {
            body.push_str(&format!("-- FILE: p{i}.vhd\n{i}\n"));
        }
        fixture("downto elab | FileCheck %s", &body)
    };
    run(REG, Tool::NativeInvocation(echo), &many(64)).unwrap();
    let e = run(REG, Tool::NativeInvocation(sentinel), &many(65)).unwrap_err();
    assert!(e.starts_with("line 131:"), "{e}");
    let big = "x".repeat(512 * 1024);
    let text = fixture(
        "downto elab | FileCheck %s",
        &format!("-- CHECK: args\n-- FILE: a\n{big}\n-- FILE: b\n{big}\n"),
    );
    let e = run(REG, Tool::NativeInvocation(sentinel), &text).unwrap_err();
    assert!(e.contains("split files exceed"), "{e}");
    let text = fixture(
        "downto elab --quiet --stderr=args 2>&1 | FileCheck %s",
        &format!(
            "-- CHECK: args\n-- FILE: a\n{big}\n-- FILE: b\n{}",
            &big[2..]
        ),
    );
    run(REG, Tool::NativeInvocation(echo), &text).unwrap();
}

#[test]
fn argument_tokens() {
    for tool in tools() {
        let text = fixture(
            "downto elab -g W=8 --lib=work:%s +opt @rsp a,b q.vhd | FileCheck %s",
            "-- CHECK: args: elab -g W=8 --lib=work:input.vhd +opt @rsp a,b q.vhd\n",
        );
        run(REG, tool, &text).unwrap();
    }
    let long = "a".repeat(257);
    let expands = "%s".repeat(128);
    let too_many = vec!["x"; 33].join(" ");
    for args in [
        "$(id)",
        "`id`",
        "'a'",
        "\"a\"",
        "a;b",
        "a&&b",
        "a>out",
        "<in",
        "a*",
        "a?",
        "~/x",
        "$HOME",
        "a\\b",
        "/etc/passwd",
        "work=/etc/passwd",
        "--lib=a:/abs",
        "a,/abs",
        "../x",
        "a/../../x",
        "x..",
        "%t",
        "%S",
        "%%",
        "%",
        "a%sb%d",
        "é",
        "2>&1 x",
        "2>&1 2>&1",
        long.as_str(),
        expands.as_str(),
        too_many.as_str(),
    ] {
        let text = fixture(
            &format!("downto elab {args} | FileCheck %s"),
            "-- CHECK: x\n",
        );
        let e = run(REG, Tool::NativeInvocation(sentinel), &text).unwrap_err();
        assert!(e.starts_with("line 1:"), "{args:?}: {e}");
    }
    for run_line in [
        "downto elab %s | FileCheck --allow-empty --strict %s",
        "downto elab %s | FileCheck %s %s",
        "downto elab %s | FileCheck -v %s",
        "downto elab %s |",
        "downto elab %s",
        "downto %s | FileCheck %s",
    ] {
        let e = run(
            REG,
            Tool::NativeInvocation(sentinel),
            &fixture(run_line, "-- CHECK: x\n"),
        )
        .unwrap_err();
        assert!(e.starts_with("line 1:"), "{run_line:?}: {e}");
    }
}

#[test]
fn exit_status_expectations() {
    for tool in tools() {
        let with = |run_line: &str| run(REG, tool, &fixture(run_line, "-- CHECK: args\n"));
        with("not --status 3 downto elab --exit=3 | FileCheck %s").unwrap();
        with("not --status 1 downto elab --exit=1 | FileCheck %s").unwrap();
        with("not --status 255 downto elab --exit=255 | FileCheck %s").unwrap();
        with("not downto elab --exit=1 | FileCheck %s").unwrap();
        let e = with("not --status 3 downto elab --exit=1 | FileCheck %s").unwrap_err();
        assert!(e.contains("unexpected exit 1"), "{e}");
        let e = with("not downto elab --exit=3 | FileCheck %s").unwrap_err();
        assert!(e.contains("unexpected exit 3"), "{e}");
        let e = with("not --status 3 downto elab | FileCheck %s").unwrap_err();
        assert!(e.contains("unexpected exit 0"), "{e}");
        // Abnormal termination never satisfies a status expectation.
        for status in ["134", "6", "101", "1"] {
            let e = with(&format!(
                "not --status {status} downto elab --abort | FileCheck %s"
            ))
            .unwrap_err();
            assert!(!e.contains("unexpected exit"), "{e}");
        }
    }
    for run_line in [
        "not --status 0 downto elab | FileCheck %s",
        "not --status 256 downto elab | FileCheck %s",
        "not --status 02 downto elab | FileCheck %s",
        "not --status -1 downto elab | FileCheck %s",
        "not --status x downto elab | FileCheck %s",
        "not --status downto elab | FileCheck %s",
        "not --status=2 downto elab | FileCheck %s",
        "--status 2 downto elab | FileCheck %s",
        "not not downto elab | FileCheck %s",
        "not --crash downto elab | FileCheck %s",
    ] {
        let e = run(
            REG,
            Tool::NativeInvocation(sentinel),
            &fixture(run_line, "-- CHECK: x\n"),
        )
        .unwrap_err();
        assert!(e.starts_with("line 1:"), "{run_line:?}: {e}");
    }
}

#[test]
fn allow_empty_output() {
    for tool in tools() {
        let quiet = |run_line: &str, checks: &str| run(REG, tool, &fixture(run_line, checks));
        quiet(
            "downto elab --quiet | FileCheck --allow-empty %s",
            "-- CHECK-NOT: error\n",
        )
        .unwrap();
        quiet(
            "downto elab --quiet 2>&1 | FileCheck --allow-empty %s",
            "-- CHECK-NOT: error\n-- CHECK-NOT: warning\n",
        )
        .unwrap();
        quiet(
            "not --status 2 downto elab --quiet --exit=2 | FileCheck --allow-empty %s",
            "-- CHECK-NOT: error\n",
        )
        .unwrap();
        // Without the flag empty output stays an error, as in FileCheck.
        let e = quiet(
            "downto elab --quiet | FileCheck %s",
            "-- CHECK-NOT: error\n",
        )
        .unwrap_err();
        assert!(e.starts_with("line 2:"), "{e}");
        let e = quiet(
            "downto elab --quiet | FileCheck --allow-empty %s",
            "-- CHECK-NOT: error\n-- CHECK: something\n",
        )
        .unwrap_err();
        assert!(e.starts_with("line 3:"), "{e}");
        let e = quiet(
            "downto elab --quiet --stderr=error 2>&1 | FileCheck --allow-empty %s",
            "-- CHECK-NOT: error\n",
        )
        .unwrap_err();
        assert!(e.starts_with("line 2:"), "{e}");
        // Nonempty output still runs NOT-only checks.
        quiet("downto elab | FileCheck %s", "-- CHECK-NOT: error\n").unwrap();
        quiet(
            "downto elab | FileCheck --allow-empty %s",
            "-- CHECK-NOT: args\n",
        )
        .unwrap_err();
    }
}

#[test]
fn legacy_native_rejects_new_inputs() {
    fn legacy(_: &str) -> Output {
        Output {
            status: 0,
            stdout: "args\n".into(),
            stderr: String::new(),
        }
    }
    run(
        REG,
        Tool::Native(legacy),
        &fixture("downto elab %s | FileCheck %s", "-- CHECK: args\n"),
    )
    .unwrap();
    for text in [
        fixture("downto elab %s -g W=8 | FileCheck %s", "-- CHECK: args\n"),
        fixture("downto elab | FileCheck %s", "-- CHECK: args\n"),
        fixture("downto elab input.vhd | FileCheck %s", "-- CHECK: args\n"),
        fixture(
            "downto elab %s | FileCheck %s",
            "-- CHECK: args\n-- FILE: a.vhd\n",
        ),
    ] {
        let e = run(REG, Tool::Native(legacy), &text).unwrap_err();
        assert!(e.contains("Tool::NativeInvocation"), "{e}");
    }
}
