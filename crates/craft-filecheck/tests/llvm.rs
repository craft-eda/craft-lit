use craft_filecheck::{Kind, llvm::Checks};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
// The third column is FileCheck's exit code, including invalid-check errors.
const CASES: &[(&str, &str, i32)] = &[
    ("CHECK: a b", "a\t  b", 0),
    ("CHECK: a  b", "a b", 0),
    ("CHECK: a b", "ab", 1),
    ("CHECK: a b", "a\nb", 1),
    ("CHECK: a\nCHECK-NEXT: b", "a\nb", 0),
    ("CHECK: a\nCHECK-NEXT: b", "a\r\nb", 0),
    ("CHECK: a\nCHECK-NEXT: b", "a\n\rb", 0),
    ("CHECK: a\nCHECK-NEXT: b", "a\rb", 0),
    ("CHECK: a\nCHECK-NEXT: b", "a\r\r\nb", 0),
    ("CHECK: a\nCHECK-NEXT: b", "a\r\n\rb", 0),
    ("CHECK: a\nCHECK-NEXT: b", "a\n\r\nb", 1),
    ("CHECK: a\nCHECK-NEXT: b", "a\r\n\r\nb", 1),
    ("CHECK: a\nCHECK-NEXT: b", "ab\nb", 1),
    ("CHECK: a\nCHECK-NEXT: b", "a\n\nb", 1),
    ("CHECK: a\nCHECK-SAME: b", "a \tb", 0),
    ("CHECK: a\nCHECK-SAME: b", "a\nb", 1),
    ("CHECK: aa\nCHECK-SAME: aa", "aaa", 1),
    ("CHECK-NOT: x", "", 2),
    ("CHECK-NOT: x", "y", 0),
    ("CHECK-NOT: x", "x", 1),
    ("CHECK-NOT: x\nCHECK: xy", "xy", 0),
    ("CHECK-NOT: x\nCHECK: y", "xy", 1),
    ("CHECK: a\nCHECK-NOT: ax\nCHECK: b", "axb", 0),
    ("CHECK: a\nCHECK-NOT: xb\nCHECK: b", "axb", 0),
    ("CHECK: a\nCHECK-NOT: x\nCHECK: b", "axb", 1),
    (
        "CHECK: a\nCHECK-NOT: x\nCHECK-NOT: y\nCHECK-SAME: b",
        "ayb",
        1,
    ),
    ("CHECK: a\nCHECK-NOT: b", "ab", 1),
    ("CHECK: a\nCHECK-NOT: x y", "a\nx  y", 1),
    ("CHECK-NOT: x\nCHECK-NEXT: y", "a\ny", 2),
    ("CHECK-SAME: x", "x", 2),
    ("CHECK: x\nCHECK-NEXT:\n", "x\n\n", 2),
    ("CHECK: x\nCHECK-NOT:\n", "x", 2),
];
#[test]
fn llvm_literal_corpus() {
    for &(checks, input, expected) in CASES {
        if let Some(program) = std::env::var_os("CRAFT_FILECHECK_19") {
            let path = std::env::current_exe().unwrap().with_extension("checks");
            fs::write(&path, checks).unwrap();
            let mut child = Command::new(program)
                .arg(&path)
                .stdin(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
            let out = child.wait_with_output().unwrap();
            fs::remove_file(path).unwrap();
            assert_eq!(
                out.status.code(),
                Some(expected),
                "{checks:?} on {input:?}, {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let status = match Checks::parse(checks).and_then(|c| c.verify(input)) {
            Ok(()) => 0,
            Err(e) if e.kind == Kind::Invalid => 2,
            Err(_) => 1,
        };
        assert_eq!(status, expected, "{checks:?} on {input:?}");
    }
}
#[test]
fn original_offsets() {
    let checks = "CHECK: α β\r\nCHECK-NOT:  forbidden\r\nCHECK-SAME: γ";
    let e = Checks::parse(checks)
        .unwrap()
        .verify("α\t  β   forbidden γ")
        .unwrap_err();
    assert_eq!(e.kind, Kind::Forbidden);
    assert_eq!(e.line, 2);
    assert_eq!(&checks[e.span], "forbidden");
    assert_eq!(e.search, Some("α\t  β".len().."α\t  β   forbidden ".len()));
}

#[test]
fn reject_embedded_cr() {
    let source = "CHECK: a\r-- CHECK-NOT: x\n";
    assert!(Checks::parse(source).is_err());
    Checks::parse("CHECK: a\r\nCHECK-NOT: x\r\n")
        .unwrap()
        .verify("a")
        .unwrap();
}
