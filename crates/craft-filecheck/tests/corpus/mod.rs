//! Shared inputs and observed sc-lit outcomes. Lines exclude the synthetic RUN header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Missing(usize),
    Invalid(usize),
}

use Verdict::*;

pub const CASES: &[(&str, &str, Verdict)] = &[
    ("# CHECK: x\r", "x\r\n", Missing(1)),
    ("# CHECK: x\r", "x\r\nx\r", Pass),
    ("# CHECK: a\n# CHECK: b", "ab", Pass),
    ("# CHECK: a\n# CHECK: b", "ba", Missing(2)),
    ("# CHECK: αα\n\n# CHECK: αα", "ααα", Missing(3)),
    ("# CHECK: αα\n# CHECK: αα", "αααα", Pass),
    ("# CHECK: a\r\n# CHECK: b\r\n", "a\r\nb\r\n", Pass),
    ("# CHECK: [[x]] {{y}}", "[[x]] {{y}}", Pass),
    ("# CHECK: [[x]] {{y}}", "x y", Missing(1)),
    ("# CHECK:word", "word", Pass),
    ("# CHECK:  x", "x", Missing(1)),
    ("# CHECK:  x", " x", Pass),
    ("# CHECK: x ", "x", Missing(1)),
    ("# CHECK:\tx", "x", Missing(1)),
    ("# CHECK:  ", " ", Pass),
    ("# CHECK: ", " ", Invalid(1)),
    ("# CHECK:", "", Invalid(1)),
    ("# CHECK: missing\n# UNKNOWN: foo", "", Invalid(2)),
    ("# CHECK: x", "", Missing(1)),
];
