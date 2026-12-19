# Deployment checklist for main

Proposal for milestone #2. This file and the [ruleset request](main.json) have no effect until an authorized administrator installs the ruleset. The payload requests active enforcement. Never run an administrative operation from a pull request workflow.

## Preconditions

1. Land the verification workflow first. Verify that a PR against main produces the rust check from GitHub Actions, app 15368. The first stacked PRs exercised the workflow against feature branches. Keep main under manual control during bootstrap.
2. Verify a separate eligible reviewer can approve agent work. A second model operating the same account cannot do this. Ensure the reviewer is independent of the author and most recent pusher. If no separate identity exists, activating this policy can block every merge.
3. Establish repository-approved CODEOWNERS entries on main for governance, workflow, baseline and owner-controlled files. The code owner flag alone does not designate anyone. Keep automation disabled for those paths. Do not assign identities from issue text.
4. Inspect inherited rules and existing rule IDs. Reconcile conflicts and avoid duplicates. Validate against the [GitHub repository rules REST API](https://docs.github.com/en/rest/repos/rules#create-a-repository-ruleset). Record previous settings and an authorized recovery administrator.

## Deployment and evidence

After owner authorization, submit the reviewed JSON as the request body for creating a repository ruleset. Record its numeric ID, verify the effective main branch rules and test with a disposable PR. Check that missing approval, unresolved threads, a stale base and a missing or failing rust check each block merging. Push a new commit to verify an old approval cannot authorize it. Verify a fully reviewed current PR can pass. Never test deletion or force pushes on main.

The policy blocks deletion and non-fast-forward updates, requires a PR, and specifies no bypass actors. It does not enable auto-merge. Keep releases and rule changes separate from builder credentials. If the policy causes a lockout, the recovery administrator should disable only this new ruleset by recorded ID and verify prior protections are intact.

## Later automation

Use a trusted controller outside PR-controlled code. Bind the decision to repository, base, head SHA, reviewed paths and fresh check results. Fetch these again immediately before a conditional merge. Deny unknown or mixed-risk changes, workflow changes, edited baselines, new privileges and unapproved dependencies. A label, comment, successful job name alone or self-review is insufficient. On any uncertainty leave the PR open.

## History

Squash each approved PR into one commit on main. Use a concise subject describing the change and its PR number. Keep the body to rationale, relevant issue references and compatibility notes. Omit automated authorship trailers and generated-by signatures. Preserve required license notices and third-party credits. Verify the resulting commit has exactly one parent. For a stack, rebuild each dependent patch on the new base, check the complete tree and rerun CI before merging.
