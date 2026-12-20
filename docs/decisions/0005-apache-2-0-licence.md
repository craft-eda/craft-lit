# 0005 • Apache-2.0 licence

## Context

The specification required the licensing of Craft Lit files to be decided before code is imported, and requires Apache-2.0 notices to stay on material extracted from sc-lit. The repository had no licence, so consumers that depend on it by Git revision received no grant.

## Alternatives

MIT OR Apache-2.0 lets a user take the work without the patent grant and differs from the extracted material. MIT alone has no patent grant. Staying unlicensed gives consumers no right to use the code.

## Decision

The owner licenses Craft Lit under the Apache License 2.0. `LICENSE` at the repository root holds the unmodified licence text, and every crate manifest declares `license = "Apache-2.0"`.

## Consequences

New files and material extracted from sc-lit share one licence, and extracted material keeps its attribution and notices. Dependencies must have licences compatible with distribution under Apache-2.0. No previous decision is superseded.
