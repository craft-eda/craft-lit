# 0001 • Agent review and verification

Proposed · Owner decision required for enforcement

## Context

Agents produce all code. A passing suite can miss incorrect requirements or a change that weakens its own tests. The first milestone needs evidence independent of the builder.

## Decision

Track the milestone in issue #2. Prefix issues with the plan ID. Use enhancement for planned behavior, bug for a reproducible failure and documentation for decisions or tracking. Mark the risk and affected paths in the issue. Keep one implementation per branch. Link PRs to the issue. Record the tested SHA, new counterexample, test results and remaining limits. A planner may split work without modifying approved semantics.

Use a separate reviewer and a read-only verification workflow. The owner should require PRs, an independent approval with stale approvals dismissed, and the rust job from GitHub Actions on main after its first verified run. Block force pushes and deletion. Protect workflow, policy and acceptance baseline changes with owner review. Do not authorize autonomous merges until enforcement and actor separation have been tested. A subagent review alone cannot satisfy a GitHub approval rule.

## Alternatives and consequences

Self-approval reduces latency but removes the independent check. Requiring owner-written code would defeat the development model. Keep the merge manual while controls are being established. Roll back tooling through a separate reviewed revert, preserving failure evidence.

Run `cargo xtask report` after a successful cargo test to check docs/examples.tsv. It replaced tools/report.py (#21) with identical output; repository tooling is Rust only. This lists linked examples and missing specification IDs. Keep standards conformance separate until a clause inventory exists. Report ignored and failed tests using the Cargo log.
