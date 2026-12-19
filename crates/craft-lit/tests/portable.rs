use craft_lit::{Output, Tool, run};
fn sample(_: &str) -> Output {
    Output {
        status: 0,
        stdout: "a   b\r\nc".into(),
        stderr: String::new(),
    }
}
#[test]
fn portable_directives() {
    let source = "-- RUN: test %s | FileCheck %s\n-- CHECK: a\n-- CHECK-SAME: b\n-- CHECK-NOT: x\n-- CHECK-NEXT: c";
    run("test", Tool::Native(sample), source).unwrap();
    run("test", Tool::Native(sample), &source.replace('\n', "\r\n")).unwrap();
    let e = run(
        "test",
        Tool::Native(sample),
        &source.replace("NEXT", "SAME"),
    )
    .unwrap_err();
    assert!(e.contains("line 5"), "{e}");
}
#[test]
fn malformed_before_dispatch() {
    fn sentinel(_: &str) -> Output {
        panic!("dispatched malformed plan")
    }
    for malformed in [
        "CHECK-NEXT: a",
        "CHECK: a\r-- CHECK-NOT: x",
        "CHECK: a\r\r\n",
        "CHECK-SAME: a",
        "CHECK-NOT:",
        "CHECK-DAG: a",
        "CHECK-NEXT: {{regex}}",
        "CHECK-NOT: [[x]]",
    ] {
        let e = run(
            "test",
            Tool::Native(sentinel),
            &format!("-- RUN: test %s | FileCheck %s\n-- {malformed}"),
        )
        .unwrap_err();
        assert!(e.contains("line 2"), "{e}");
    }
}
