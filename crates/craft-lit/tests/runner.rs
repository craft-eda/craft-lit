use craft_lit::{Output, Tool, run};
use std::process::Command;
const ENTITY: &str = include_str!("fixtures/entity.vhd");
const NEG: &str = "reject\n-- RUN: not downto lex %s 2>&1 | FileCheck %s\n-- CHECK: expected";
fn fake(input: &str) -> Output {
    if input.starts_with("panic") {
        panic!("expected")
    }
    if input.starts_with("usage") {
        return Output {
            status: 2,
            stdout: "expected".into(),
            stderr: String::new(),
        };
    }
    if input.starts_with("reject") {
        Output {
            status: 1,
            stdout: String::new(),
            stderr: "expected".into(),
        }
    } else {
        Output {
            status: 0,
            stdout: "0..6 Entity\n".into(),
            stderr: String::new(),
        }
    }
}
#[test]
fn rejects_invalid_plans() {
    for input in [
        ENTITY.replace("lex", "parse"),
        ENTITY.replace("downto", "other"),
        ENTITY.replace("lex", "lex;"),
        ENTITY.replace("%s |", "%s && echo |"),
        ENTITY.replace("CHECK:", "CHECK-SAME:"),
        ENTITY.replace("CHECK:", "CHECK: [[regex]]"),
        ENTITY.replace("RUN:", "RUN: other\n-- RUN:"),
        ENTITY.replace("%s |", "%t |"),
    ] {
        assert!(
            run("downto:lex", Tool::Native(fake), &input).is_err(),
            "{input}"
        );
    }
}
#[test]
fn matching_modes() {
    let prog = std::path::Path::new(env!("CARGO_BIN_EXE_craft-lit")).with_file_name(format!(
        "probe-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    assert!(
        Command::new("rustc")
            .args(["--edition=2024", "tests/fixtures/probe.rs", "-o"])
            .arg(&prog)
            .status()
            .unwrap()
            .success()
    );
    for tool in [Tool::Native(fake), Tool::External(&prog)] {
        run("downto:lex", tool, ENTITY).unwrap();
        run("downto:lex", tool, NEG).unwrap();
        assert!(run("downto:lex", tool, &NEG.replace("reject", "panic")).is_err());
        assert!(
            run("downto:lex", tool, &NEG.replace("reject", "usage"))
                .unwrap_err()
                .contains("unexpected exit 2")
        );
        assert!(run("downto:lex", tool, &NEG.replace("2>&1 ", "")).is_err());
        assert!(
            run("downto:lex", tool, &ENTITY.replace("0..6", "1..7"))
                .unwrap_err()
                .contains("line 3")
        );
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| run("downto:lex", tool, ENTITY).unwrap());
            }
        });
    }
    let result = Command::new(env!("CARGO_BIN_EXE_craft-lit"))
        .arg("--tool")
        .arg(format!("downto:lex={}", prog.display()))
        .arg("tests/fixtures/entity.vhd")
        .output()
        .unwrap();
    std::fs::remove_file(prog).unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"PASS tests/fixtures/entity.vhd\n");
}
#[test]
fn missing_is_not_rejection() {
    assert!(
        run(
            "downto:lex",
            Tool::External(std::path::Path::new("missing-tool")),
            NEG
        )
        .is_err()
    );
}

#[test]
fn malformed_extra_directives() {
    for extra in [
        "CHECK{LITERAL}: absent",
        "CHECK_NEXT: absent",
        "RUN= bad",
        "RUN; bad",
    ] {
        let input = format!("{ENTITY}-- {extra}");
        let error = run("downto:lex", Tool::Native(fake), &input).unwrap_err();
        assert!(error.contains("line 4"), "{error}");
    }
    run(
        "downto:lex",
        Tool::Native(fake),
        &format!("{ENTITY}-- RUNNING the test\n-- CHECKSUM computed"),
    )
    .unwrap();
}

#[test]
fn merged_output_limit() {
    fn large(_: &str) -> Output {
        Output {
            status: 1,
            stdout: "expected".to_owned() + &"x".repeat(1024 * 1024 - 8),
            stderr: "!".into(),
        }
    }
    run("downto:lex", Tool::Native(large), &NEG.replace("2>&1 ", "")).unwrap();
    assert_eq!(
        run("downto:lex", Tool::Native(large), NEG).unwrap_err(),
        "output limit exceeded"
    );
}
