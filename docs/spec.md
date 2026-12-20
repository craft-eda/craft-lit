# Craft Lit • Founding specification

Draft 0.1 · Review before implementation · Rust 2024, stable

## Purpose

A developer can reduce a failing compiler test to a source file, reproduce it with one command and compare the result with LLVM tooling. SiliconCraft can migrate its existing pass tests without changing what passes. Downto can run the same VHDL examples in memory and through its real CLI.

## CL-01 • Separate matching from execution

The first library, craft-filecheck, accepts check text, actual output and an explicit matching profile. Return structured failures with the directive span, search interval, nearby actual text and active captures. No I/O or shell. Preserve input offsets, including CRLF mapping. A malformed or unsupported directive is a configuration error even when failure was expected.

The craft-lit library discovers fixtures in stable relative path order, lowers directives to a typed execution plan and invokes registered tools. The CLI is a thin host. Pass input bytes, arguments, virtual files, status and separate stdout/stderr through the same contract in both execution modes. An in-process callback gets fresh per-case state. No process-global cwd, environment mutations or output capture.

## CL-02 • Two explicit profiles

| Profile | Contract | Authority |
|---|---|---|
| siliconcraft-literal | Match the pinned sc-lit behavior including repeated DAG strings, whitespace, unknown directives and blessing | Existing tests plus old/new corpus replay |
| llvm-subset | Match supported upstream behavior, including errors and whitespace rules | Pinned LLVM FileCheck and lit, tested separately |

Keep SiliconCraft directives SDC, EXPECT-REF, MUTATE and pipeline evaluation in sc-lit. Existing sc-lit treats brackets and braces literally. Never reinterpret an old fixture as regex. Keep attribution and Apache-2.0 notices on extracted material. Decide the licensing of new Craft Lit files before importing code.

Start with literal CHECK, NEXT, NOT and DAG in the legacy profile. For LLVM compatibility add SAME, LABEL, COUNT, prefix selection, regex, captures and references incrementally. Publish a support table by feature and LLVM version. Differential cases must include failures, repeated strings, empty matches, overlapping DAG candidates, NOT at EOF, label boundaries and unmatched captures. Unsupported semantics fail explicitly. Do not claim general shell or regex compatibility.

## CL-03 • Portable fixtures

Recognize configured comment markers and retain original text for tools that report source locations. A fixture may have multiple RUN lines. Begin with tool arguments, %s, %S, %t, pipes, explicit stderr merging, expected ordinary failure and FileCheck. Parse a restricted grammar. Reject arbitrary shell evaluation. Treat a missing executable, panic, signal, timeout or parse failure as infrastructure failure, never as a successful negative test. Test output streams and exit status independently.

Example using Downto's proposed CLI

```vhdl
-- RUN: downto check %s --emit=constants | FileCheck %s
package widths is
  constant width : positive := 8;
end package;
-- CHECK: @width = 8
```

Extend with split-file, REQUIRES, UNSUPPORTED and XFAIL. XPASS fails CI. Report skips with reasons. Provide stable case IDs, filtering, sharding, private temporary directories, ordered reports and bounded output. Plan JSON and JUnit exporters. Keep diagnostic extraction in adapters and share location, severity, code and multiplicity checks. Reject unexpected diagnostics. Blessing is explicit, reviewable and disabled in CI.

### CL2.1 implementation boundary

The [initial runner](decisions/0002-runner.md) accepts one RUN line and ordered literal CHECK directives. It passes a UTF-8 source to a registered callback or writes it to input.vhd in a private tool directory. The CLI sorts explicitly supplied paths. Plain `not` expects exit 1. Native callbacks control their own execution time. General command pipelines, directory discovery and sharding remain targets for later slices.

### CL3.1 implementation boundary

Portable checks use a separate literal matcher. CHECK, CHECK-NEXT and CHECK-SAME consume the earliest non-overlapping occurrence. The latter two require respectively one and zero line breaks from the previous match. CHECK-NOT covers only complete occurrences inside the intervening region or through EOF. Normalize horizontal spaces and tabs while retaining original UTF-8 byte offsets. Reject empty output and invalid plans. Validate the entire plan before tool dispatch. Preserve both earlier literal profiles.

The [compatibility matrix and replay instructions](../README.md#portable-checks) scope parity to tested cases. Unsupported directives still fail explicitly.

### CL3.2 portable expression subset

Parse and validate the [documented syntax](../README.md#portable-expressions) before dispatch. Normalize horizontal whitespace before matching. Each positive capture introduces a distinct name. Later references consume escaped literal values. Reject unknown names, duplicate definitions and definitions inside NOT. Report expansion or compilation limit failures as invalid checks, even on negative directives. Preserve literal bracket and brace handling in the SiliconCraft and trimmed profiles.

### CL4.1 fixture inputs and expectations

A [split-file fixture](decisions/0004-fixture-inputs.md) declares parts with `FILE: NAME` comment lines. Each part runs to the next marker or end of file and is staged verbatim under its validated relative name beside `input.vhd`. Directives are collected from the whole fixture and reported with fixture line numbers. Reject absolute, parent, hidden, duplicate, case-colliding and file-versus-directory names, more than 64 parts and more than 1 MiB of part text before dispatch.

Literal RUN arguments between the action and the pipe become individual argv entries. `%s` expands to `input.vhd`. Reject shell syntax, other substitutions, `..` and absolute segments. `not --status N` expects exactly status N. `FileCheck --allow-empty` lets empty output satisfy NOT-only checks. Callbacks registered as invocations receive the same argv and files as an external tool. A text-only callback rejects fixtures it cannot faithfully receive.

## CL-04 • Verification and migration

Run Cargo tests without installed LLVM. A distinct CI job runs the portable corpus under pinned llvm-lit and FileCheck, plus native and external Craft Lit modes. Compare verdicts and meaningful output. Upstream tests use a lit configuration with VHDL suffixes and tool substitutions. Keep downstream commands in downstream repositories. Make no LLVM dependency mandatory in the core.

Pin a SiliconCraft revision. Record old verdicts and blessing output before porting. Run both engines on that same corpus in a separate SiliconCraft PR. Any unexplained change blocks migration. Preserve the old adapter until parity is demonstrated. No automatic edits to consumer repositories.
