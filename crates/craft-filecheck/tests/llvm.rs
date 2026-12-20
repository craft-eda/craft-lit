use craft_filecheck::{Kind, llvm::Checks};
use std::{fs, process::Command};
// The third column is FileCheck's exit code, including invalid-check errors.
const CASES: &[(&str, &str, i32)] = &[
    ("CHECK: {{[a-b-c]}}", "a", 2),
    ("CHECK: {{[a-z-A-Z]}}", "a", 2),
    ("CHECK: {{[a-z-]}}", "-", 0),
    ("CHECK: {{[-a-z]}}", "-", 0),
    ("CHECK: [[V:a]]]", "a]", 0),
    ("CHECK: [[V:a]]\nCHECK: [[V]]]", "a a]", 0),
    ("CHECK: [[V:[a-z]]]]", "a]", 0),
    ("CHECK: id={{[0-9]+}}", "id=42", 0),
    ("CHECK: id={{[0-9]+}}", "id=x", 1),
    ("CHECK: [[ID:[a-z]+]]\nCHECK-SAME: [[ID]]", "ab ab", 0),
    ("CHECK: [[ID:[a-z]+]]\nCHECK-SAME: [[ID]]", "ab ax", 1),
    ("CHECK: [[N:[0-9]]]\nCHECK-NEXT: [[N]]", "7\n7", 0),
    ("CHECK: [[N:[0-9]+]]\nCHECK-NEXT: [[N]]", "42\n4", 1),
    ("CHECK: [[N:[0-9]+]]\nCHECK-NOT: [[N]]", "42 42", 1),
    ("CHECK: [[N:[0-9]+]]\nCHECK-NOT: [[N]]", "42 41", 0),
    ("CHECK: [[V:[a-z.]+]]\nCHECK: [[V]]", "a.b axb", 1),
    ("CHECK: [[V:[a-z.]+]]\nCHECK: [[V]]", "a.b a.b", 0),
    (
        "CHECK: [[A:[a-z]+]]:[[B:[0-9]+]]\nCHECK: [[B]]:[[A]]",
        "foo:42 42:foo",
        0,
    ),
    (
        "CHECK: [[ID:[a-zA-Z_][a-zA-Z_0-9]*]]\nCHECK: [[ID]]",
        "_name42 _name42",
        0,
    ),
    ("CHECK: [[ID:[a-z]+]]\nCHECK: [[ID]]", "ab a", 1),
    ("CHECK: {{a?b+}}", "bb", 0),
    ("CHECK: 1.{{[0-9]+}}", "1x5", 1),
    ("CHECK: {{[0-9]+\\.[0-9]+}}", "1.5", 0),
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
// Outcomes under FileCheck --allow-empty, which accepts an empty input.
const ALLOW_EMPTY: &[(&str, &str, i32)] = &[
    ("CHECK-NOT: x", "", 0),
    ("CHECK-NOT: x\nCHECK-NOT: y", "", 0),
    ("CHECK: x", "", 1),
    ("CHECK-NOT: x\nCHECK: y", "", 1),
    ("CHECK-NOT: x", "x", 1),
    ("CHECK-NOT: x", "y", 0),
    ("CHECK: x\nCHECK-NOT: y", "x", 0),
    ("CHECK-NOT: x\nCHECK-NEXT: y", "", 2),
    ("CHECK-NOT: {{[a-", "", 2),
];
#[test]
fn llvm_literal_corpus() {
    replay(CASES, false);
}
#[test]
fn llvm_allow_empty_corpus() {
    replay(ALLOW_EMPTY, true);
}
fn replay(cases: &[(&str, &str, i32)], allow_empty: bool) {
    for &(checks, input, expected) in cases {
        if let Some(program) = std::env::var_os("CRAFT_FILECHECK_19") {
            // FileCheck may reject a pattern before reading stdin. Prepare both
            // files before launch so its early exit cannot race a pipe write.
            let base = std::env::current_exe().unwrap();
            let pid = std::process::id();
            let path = base.with_extension(format!("{pid}.checks"));
            let data = base.with_extension(format!("{pid}.input"));
            fs::write(&path, checks).unwrap();
            fs::write(&data, input).unwrap();
            let out = Command::new(program)
                .args(allow_empty.then_some("--allow-empty"))
                .arg(&path)
                .stdin(fs::File::open(&data).unwrap())
                .output()
                .unwrap();
            fs::remove_file(data).unwrap();
            fs::remove_file(path).unwrap();
            assert_eq!(
                out.status.code(),
                Some(expected),
                "{checks:?} on {input:?}, {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let status = match Checks::parse(checks).and_then(|c| {
            if allow_empty {
                c.verify_allowing_empty(input)
            } else {
                c.verify(input)
            }
        }) {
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
    assert!(Checks::parse("CHECK: a\r").is_err());
    Checks::parse("CHECK: a\r\nCHECK-NOT: x\r\n")
        .unwrap()
        .verify("a")
        .unwrap();
}

#[test]
fn bounded_patterns() {
    for invalid in [
        "CHECK-NOT: [[ID:a]]",
        "CHECK: [[ID:a]]\nCHECK: [[ID:b]]",
        "CHECK: [[ID:a]][[ID:b]]",
        "CHECK: {{[a--b]}}",
    ] {
        assert!(Checks::parse(invalid).is_err(), "{invalid}");
    }
    assert!(Checks::parse(&format!("CHECK: {{{{{}}}}}", "x".repeat(4096))).is_err());
    let checks = Checks::parse("CHECK: [[word:a+]]\nCHECK: [[word]]").unwrap();
    assert_eq!(
        checks.verify(&"a".repeat(4097)).unwrap_err().kind,
        Kind::Invalid
    );
    assert!(checks.verify("a a").is_ok());
}
