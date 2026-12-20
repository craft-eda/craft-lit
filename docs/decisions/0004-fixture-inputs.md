# 0004 • Split files, tool arguments and exit status

## Context

Downto's later stages bind design units across logical libraries and elaborate a chosen top with generic overrides. One fixture must describe several source files, pass literal options to the tool, expect a specific diagnostic exit status and assert that a clean run prints nothing. Fixtures stay readable as VHDL. The runner still evaluates no shell.

## Decision

A comment line `FILE: NAME` (after any recognized comment marker) starts a part that runs to the next marker or end of fixture. The marker line itself belongs to no part. Text before the first marker belongs to no part. Each part is staged verbatim, including any directive comments and line endings, so line numbers and byte offsets inside a part count from the line after its marker. The whole fixture is still staged as `input.vhd`. RUN and CHECK directives are collected from the whole fixture, and failures report fixture line numbers.

A name is a relative path of at most eight `/`-separated segments and 128 bytes. Each segment starts with an ASCII letter, digit or underscore, continues with letters, digits, `_`, `.` or `-`, and does not end in a dot. A name may not equal `input.vhd` or another part, or be a directory of another part, ignoring ASCII case. A fixture holds at most 64 parts and 1 MiB of part text.

The RUN line is `[not [--status N]] TOOL [ACTION] [ARG...] [2>&1] | FileCheck [--allow-empty] %s`. Each argument is passed as one argv entry. Allowed bytes are ASCII letters, digits and `._,:=+@/-`, plus `%s`, which expands to `input.vhd` anywhere in a token. A token is at most 256 bytes after expansion and a RUN has at most 32 arguments. A token is rejected if it contains `..` or if a segment separated by `=`, `,`, `:`, `+` or `@` begins with `/`. `not` expects status 1. `not --status N` expects exactly N in 1 to 255, written without leading zeros. A signal, timeout, panic or missing program fails regardless.

`--allow-empty` mirrors FileCheck. Empty output then satisfies NOT directives and fails positive ones. Without it, empty output remains an error.

`Tool::NativeInvocation` receives an `Invocation` holding argv after the program name and every staged file by relative path. `Tool` is non-exhaustive. `Tool::Native` keeps its text-only signature and rejects a fixture unless its only argument is a literal `%s` and it declares no parts, rather than silently ignore the rest. External tools run in a `work` directory whose capture files live outside it, so any valid part name is available.

## Alternatives

LLVM split-file uses `#--- name` and a separate RUN step. Its marker is not a VHDL comment, and the extra step would require command sequencing. Stripping directives from parts would make them look clean, but would shift columns and lines relative to the fixture and complicate diagnostics. Mapping part lines to fixture lines would suit tools that echo whole files but would make in-part positions differ from what a user writes in a standalone file. A dedicated `CHECK-EMPTY`-style directive would diverge from FileCheck, whose `--allow-empty` already covers NOT-only checks. Plain `not` cannot distinguish a diagnostic from a usage error. LLVM's `not --crash` would invite expected crashes, which this runner treats as harness failures.

## Consequences

Every previously accepted fixture keeps its meaning, because `FILE:` lines and extra arguments were errors. Matching on `Tool` outside this crate needs a wildcard arm, so later variants are additive. `Invocation` is non-exhaustive so it can gain fields. Token rules keep substitutions inside the working directory. They do not stop a trusted tool from interpreting a literal such as `-I/x` as an absolute path. Names follow POSIX rules. Windows drive forms and reserved device names such as `con` or `aux.vhd` are not rejected. Exact emptiness needs NOT directives that cover what the tool could print, since negated classes are unsupported. Validation still happens before dispatch.
