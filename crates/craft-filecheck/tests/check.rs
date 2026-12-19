use craft_filecheck::{Kind, check};

const PAIR: &str = "# CHECK: one\r\n# CHECK: two\r\n";

#[test]
fn ordered() {
    check(PAIR, "one and two").unwrap();
    check(PAIR, "one\ntwo").unwrap();
}

#[test]
fn reversed_or_missing() {
    for actual in ["two one", "one"] {
        let err = check(PAIR, actual).unwrap_err();
        assert_eq!(err.kind, Kind::Missing);
        assert_eq!(err.line, 2);
        assert_eq!(&PAIR[err.span], "two");
    }
}

#[test]
fn literal_brackets() {
    check("# CHECK: [[word]]", "[[word]]").unwrap();
    assert!(check("# CHECK: [[word]]", "word").is_err());
}

#[test]
fn malformed_is_distinct() {
    for s in ["# CHECK:", "# CHECK-NEXT: foo", ""] {
        assert_eq!(check(s, "foo").unwrap_err().kind, Kind::Invalid);
    }
}

#[test]
fn trimmed_literal_can_end_inside_crlf() {
    check("# CHECK: x\r ", "x\r\n").unwrap();
}
