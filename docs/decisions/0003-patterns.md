# 0003 • Bounded portable patterns

## Context

Portable fixtures need to reuse values such as generated IDs. LLVM is optional in the ordinary Rust suite. Rust and POSIX regex engines can choose different matches for the same expression.

## Decision

Use the Rust regex crate with only the std feature, pinned by Cargo.lock. Accept a [restricted syntax](../../README.md#portable-expressions) before compiling. Reject alternation, user groups, nullable fragments, backreferences and unsupported escapes. Substitute earlier captures only as escaped text. Recompile dynamic checks with their actual values during each verification. Keep plain literal searches on the existing string path.

Limit normalized dynamic directive text and each capture to 4,096 bytes, expanded expressions to 16,384 bytes and the compiled regex size setting to 512 KiB per expression. These limits apply per pattern. They do not provide a whole-suite resource budget. Validate syntax before executing a tool. Value-dependent bounds can fail only after matching starts.

## Alternatives and verification

An LLVM subprocess would add a required host dependency. A bespoke regex engine would expand maintenance and conformance work. The supported subset has an opt-in FileCheck 19.1.7 replay and independent invalid-pattern tests. Any expansion needs additional differential examples.
