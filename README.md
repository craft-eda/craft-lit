# Craft Lit

A Rust testing framework for compiler fixtures with a documented LLVM-compatible subset.

Early development. The runner and literal matcher are available from source.

- [Founding specification](docs/spec.md)
- [Delivery plan and first issue](docs/plan.md)
- [Agent operating agreement](AGENTS.md)

The owner approves scope. Agents write implementation, tests and documentation. The proposed controls below require separate configuration before autonomous merges.

## Run a fixture

Build Downto separately, then register its executable and one allowed action.

```sh
cargo run -p craft-lit -- --tool downto:lex=/path/to/downto crates/craft-lit/tests/fixtures/entity.vhd
```

```vhdl
entity e is end;
-- RUN: downto lex %s | FileCheck %s
-- CHECK: 0..6 Entity
```

Pass one or more UTF-8 fixture paths. The CLI sorts them before running. The library accepts the same text with `craft_lit::run("downto:lex", Tool::Native(callback), text)` or `Tool::External(path)`. Callbacks receive the original text and return an `Output` containing status, stdout and stderr. Use a fresh compiler session inside each callback.

The current grammar accepts one RUN and one or more check directives. Start each directive with a comment marker (`--`, `#`, `//` or `;`). Register `name=path` for a command with no action. With `name:action=path` both tokens must match exactly. The final arguments must be `%s | FileCheck %s`. Craft Lit evaluates the checks internally. Additional arguments and shell expressions are unsupported.

Use `not` before the tool to expect exit 1. All other nonzero statuses, signals, missing programs and panics fail. By default only stdout is checked. Insert `2>&1` before the pipe to check combined output. External tools share a file for merged streams. Native callbacks supply stdout followed by stderr.

Register only trusted tools. External programs run with a cleared environment in a fresh working directory containing the fixture as `input.vhd`. A 10-second timeout applies to the direct child and each captured stream is limited to 1 MiB. Callbacks run in the host and must bound their own execution. These controls provide no OS sandbox.

## Portable checks

The runner uses `craft_filecheck::llvm::Checks`. Supply bare directives to the library or put them in comments in a fixture. Spaces and tabs in each run of horizontal whitespace compare as one space.

| Directive | Portable meaning |
|---|---|
| CHECK | Take the first occurrence after the previous match |
| CHECK-SAME | Require that occurrence on the previous match's line |
| CHECK-NEXT | Require that occurrence exactly one line later |
| CHECK-NOT | Forbid a complete occurrence between surrounding positive matches, including the leading or trailing region |

For example, a second occurrence on the next line cannot rescue a CHECK-NEXT whose first hit is on the current line. Use LF or CRLF in fixture sources. A bare carriage return, empty input or empty check fails. DAG remains unsupported in this runner.

### Portable expressions

```vhdl
-- CHECK: [[START:[0-9]+]]..[[END:[0-9]+]] Entity
-- CHECK-NEXT: [[END]]..{{[0-9]+}} Whitespace
-- CHECK-NOT: [[START]]..[[END]] Unsupported
```

`{{pattern}}` matches a fragment. `[[NAME:pattern]]` defines an ASCII identifier once on a positive directive. `[[NAME]]` inserts the captured text literally on later directives, including NOT. Captures are private to one verification. All text outside fragments and references stays literal.

Use ASCII letters, digits, underscores, spaces, hyphens, colons, slashes, simple positive classes such as `[A-Za-z_0-9]`, escaped punctuation such as `\.`, and greedy `+`, `?` or `*`. Each fragment must consume at least one character. Wildcards, alternation, user groups, negated classes, numeric expressions and same-line references are unsupported. See [the decision](docs/decisions/0003-patterns.md) for limits.

The [portable corpus](crates/craft-filecheck/tests/llvm.rs) records outcomes from Debian LLVM FileCheck 19.1.7. Replay it locally against that executable with

```sh
CRAFT_FILECHECK_19=/path/to/FileCheck cargo test --locked -p craft-filecheck --test llvm
```

This compares exit status for the supported examples. It does not compare diagnostic wording or invoke llvm-lit. Craft Lit always rejects an empty literal, even without a final newline, where FileCheck 19.1.7 handles some malformed checks differently.

## Literal characterization

After fetching dependencies, run `cargo test --workspace --locked` offline. The [corpus](crates/craft-filecheck/tests/corpus/mod.rs) records the verdict and failing directive line observed with [sc-lit at df499ae](https://github.com/craft-eda/siliconcraft/tree/df499ae4cbfdc0c5947bf6ed3deabf80a7c4cd53/crates/sc-lit). Each example supplies a nonempty stream of CHECK directives or a deliberately invalid directive. The replay adapter adds a synthetic RUN line and subtracts it from reported line numbers.

Use `check_with(Profile::SiliconCraftLiteral, checks, actual)` to preserve whitespace after the first optional separator space. The original `check` entry point still requires a space and trims horizontal padding. Both APIs consume checks only. Full case parsing and blessing remain future work.

The SiliconCraft profile also recognizes CHECK-NEXT (including an empty next line), CHECK-NOT (through the next match or EOF) and consecutive CHECK-DAG groups. DAG matches reserve distinct start positions and can overlap. A preceding NOT stops at the earliest DAG match. After a collision on a multibyte character, the pinned reference resumes on the next line. The matcher preserves this behavior for parity.

To verify the recorded outcomes against a local SiliconCraft clone, run these commands at the Craft Lit root with `SC` set to that clone. The replay uses a temporary directory and leaves both checkouts unchanged.

```sh
(
  set -eu
  pin=df499ae4cbfdc0c5947bf6ed3deabf80a7c4cd53
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  git -C "$SC" archive "$pin" crates/sc-lit/src | tar -x -C "$tmp"
  rustc --edition 2024 --crate-name sc_lit --crate-type lib \
    "$tmp/crates/sc-lit/src/lib.rs" -o "$tmp/libsc_lit.rlib"
  rustc --edition 2024 tools/replay.rs --extern sc_lit="$tmp/libsc_lit.rlib" -o "$tmp/replay"
  "$tmp/replay"
)
```
