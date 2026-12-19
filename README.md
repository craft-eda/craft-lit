# Craft Lit

A Rust testing framework for compiler fixtures with a documented LLVM-compatible subset.

Early development. The first library checks literal directives. No release yet.

- [Founding specification](docs/spec.md)
- [Delivery plan and first issue](docs/plan.md)
- [Agent operating agreement](AGENTS.md)

The owner approves scope. Agents write implementation, tests and documentation. The proposed controls below require separate configuration before autonomous merges.

## Literal characterization

Run `cargo test --workspace --locked` offline. The [corpus](crates/craft-filecheck/tests/corpus/mod.rs) records the verdict and failing directive line observed with [sc-lit at df499ae](https://github.com/craft-eda/siliconcraft/tree/df499ae4cbfdc0c5947bf6ed3deabf80a7c4cd53/crates/sc-lit). Each example supplies a nonempty stream of CHECK directives or a deliberately invalid directive. The replay adapter adds a synthetic RUN line and subtracts it from reported line numbers.

Use `check_with(Profile::SiliconCraftLiteral, checks, actual)` to preserve whitespace after the first optional separator space. The original `check` entry point still requires a space and trims horizontal padding. Both APIs consume checks only. Full case parsing, blessing and LLVM compatibility remain future work.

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
