# 0002 • Explicit tools for portable tests

## Context

Downto's entity fixture carries an LLVM-style RUN line in a VHDL comment. Developers need to reuse it in-process and against an executable without installing LLVM for an ordinary Rust test run.

## Decision

Parse a documented subset of RUN into a plan. Resolve the tool through the caller's registrations. Keep tool selection separate from source substitution. Dispatch by callback or direct process invocation, with the fixture path passed as one argument. Never evaluate a shell program from the fixture. Use the existing matcher for supported literal checks. Unsupported constructs are errors.

Distinguish an expected negative compiler result from a failed test harness. A missing tool, panic or process crash must fail even under a negative expectation. Keep stdout and stderr distinct unless explicitly combined. The caller controls which tools are trusted. Registration is not an operating-system sandbox. A registered tool can read files or otherwise act with the permissions of the runner.

## Alternatives and consequences

A full shell would accept more upstream tests but would also make test inputs executable programs. A callback-only design would miss CLI bugs. Retain both execution paths and exercise the same source with upstream lit and FileCheck as compatibility expands. Keep the compiler and runner dependency graphs independent.
