//! Compile separately against the pinned sc-lit library. See README.md.
#[path = "../crates/craft-filecheck/tests/corpus/mod.rs"]
mod corpus;

use corpus::{CASES, Verdict};

fn main() {
    for &(checks, actual, expected) in CASES {
        let input = format!("# RUN: fixture\n{checks}");
        let verdict = match sc_lit::Case::parse(&input) {
            Err(e) => Verdict::Invalid(e.line - 1),
            Ok(case) => match case.check(actual) {
                Ok(()) => Verdict::Pass,
                Err(e) => {
                    let line: usize = e
                        .strip_prefix("line ")
                        .unwrap()
                        .split_once(':')
                        .unwrap()
                        .0
                        .parse()
                        .unwrap();
                    if checks
                        .lines()
                        .nth(line - 2)
                        .unwrap()
                        .starts_with("# CHECK-NOT:")
                    {
                        Verdict::Forbidden(line - 1)
                    } else {
                        Verdict::Missing(line - 1)
                    }
                }
            },
        };
        assert_eq!(verdict, expected, "{checks:?} on {actual:?}");
    }
    println!("{} reference verdicts matched", CASES.len());
}
