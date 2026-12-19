# Delivery plan

Each row is a milestone. Split into independently verifiable PRs. Each PR must cite a requirement and include the smallest reproducer. Dependencies run top to bottom except where noted.

| ID | Deliverable | Exit evidence |
|---|---|---|
| CL0 | Stable Rust workspace, craft-filecheck API and characterization corpus | Clean Cargo run with positive and negative literal cases, exact error spans and CI |
| CL1 | Complete legacy matcher | Compare repeated DAG, NOT boundaries, malformed input and CRLF against pinned sc-lit |
| CL2 | craft-lit runner and CLI | Same fixture in process and as subprocess, ordinary failure distinguished from crash, runs isolated in parallel |
| CL3 | Portable LLVM subset | Feature matrix and upstream replay for passing and failing cases with pinned tools |
| CL4 | Diagnostic matching, split files, selection, reports | Unexpected note, XPASS, missing feature and sharding tests |
| CL5 | SiliconCraft adapter PR | Old/new verdict and blessing parity on the full pinned corpus, rollback by switching adapter |

## Progress

CL0 landed in #3, #4 and #6. CL1.1 (#10) covers ordered literals, NEXT, NOT and DAG. Blessing and full case parsing remain open. CL2.1 (#11) introduces registered tools and a first portable runner. See [the execution decision](decisions/0002-runner.md). Add compatibility cases before expanding the grammar. Keep LLVM parity claims scoped to tested features.

CL3.1 covers ordered literal checks, NEXT, SAME, NOT and a differential corpus replayable against FileCheck 19.1.7. CL3.2 adds a [bounded expression subset](decisions/0003-patterns.md) and subsequent named capture references. Replay now stages input before launching FileCheck to allow early rejection of invalid patterns. Broader regex syntax, numeric variables, DAG, LABEL, COUNT, alternate prefixes and automated upstream CI replay remain open.

## First agent issue • CL0.1

Create a Rust 2024 workspace with one library, craft-filecheck. Add failing tests for an ordered pair of literal CHECKs, reversed order, missing second match and literal double brackets. Implement only enough to satisfy these tests with a diagnostic pointing at the failing directive. Preserve input line numbers. No CLI, regex engine, downstream edits or imported source. Run cargo fmt --check, cargo test --workspace and cargo clippy --workspace --all-targets -- -D warnings. Attach the red and green results. A reviewer adds one independent counterexample before accepting. CL0.2 covers pinned characterization and CI.
