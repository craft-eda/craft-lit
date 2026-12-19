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
