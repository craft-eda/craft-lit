mod corpus;
use corpus::{CASES, Verdict};
use craft_filecheck::{Kind, Profile, check, check_with};

#[test]
fn pinned_literals() {
    for &(checks, actual, expected) in CASES {
        let verdict = match check_with(Profile::SiliconCraftLiteral, checks, actual) {
            Ok(()) => Verdict::Pass,
            Err(e) => match e.kind {
                Kind::Missing => Verdict::Missing(e.line),
                Kind::Forbidden => Verdict::Forbidden(e.line),
                Kind::Invalid => Verdict::Invalid(e.line),
            },
        };
        assert_eq!(verdict, expected, "{checks:?} on {actual:?}");
    }
}

#[test]
fn profile_specific_whitespace() {
    let checks = "# CHECK: α\r\n# CHECK:  β \r\n";
    check(checks, "αβ").unwrap();
    let failure = check_with(Profile::SiliconCraftLiteral, checks, "αβ").unwrap_err();
    assert_eq!(failure.line, 2);
    assert_eq!(&checks[failure.span], " β ");
    assert_eq!(failure.search, Some(2..4));
    assert_eq!(
        check("# CHECK:word", "word").unwrap_err().kind,
        Kind::Invalid
    );
}

#[test]
fn scoped_failure_intervals() {
    let checks = "# CHECK: a\r\n# CHECK-NOT: x\r\n# CHECK-DAG: c\r\n# CHECK-DAG: b";
    let e = check_with(Profile::SiliconCraftLiteral, checks, "axbc").unwrap_err();
    assert_eq!(e.kind, Kind::Forbidden);
    assert_eq!(&checks[e.span], "x");
    assert_eq!(e.search, Some(1..2));
    let checks = "# CHECK: a\n# CHECK-NEXT: b";
    let e = check_with(Profile::SiliconCraftLiteral, checks, "a\r\nα\r\nb").unwrap_err();
    assert_eq!(e.search, Some(3..5));
    assert_eq!(check(checks, "a\nb").unwrap_err().kind, Kind::Invalid);
}
