---
id: ci-security-pipeline/14
type: task
title: "The repository's settings on GitHub allow only what the workflows need"
status: ready-for-agent
blocked_by: [11]
covers: [R20]
areas: [settings/actions]
size: XS
risk: high
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: The repository's settings on GitHub allow only what the workflows need

## Outcome

GitHub refuses an action that is not on the list or not pinned, a workflow can no longer approve a pull request, and no unused secret is left.

## Why

The settings are the second half of the audit that the owner asked for. Spec: ci-security-pipeline R20, Settings.

## Interfaces

Consumes (exists at this ticket's base):
- The job id `codeql` in `security.yml`, with its output of `classify`; after this ticket `security.yml` is complete (from 11)
- `ci.yml` as 07 left it, with the names of the actions it uses.
Produces: nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Only GitHub's own actions and those that the workflows name may run, and each must be pinned to a full commit SHA. Verify: `gh api repos/alfin-efendy/ryuzi/actions/permissions` and `.../actions/permissions/selected-actions`, before and after.
- [ ] AC2 Workflows cannot approve pull requests, and the default token can only read. Verify: `gh api repos/alfin-efendy/ryuzi/actions/permissions/workflow`, before and after.
- [ ] AC3 The owner said for each of `CATALOG_FEED_PRIVATE_KEY`, `FIRST_PARTY_PRIVATE_KEY` and `NPM_TOKEN` that it is kept elsewhere or no longer needed, and only then it was deleted. Verify: the owner's words in the run's notes, and `gh secret list` shows none.
- [ ] AC4 The owner said whether the npm token is still used, and revoked it at npm if nobody uses it. Verify: the owner's words in the run's notes.
- [ ] AC5 Dependabot alerts and security updates are still on, and a run of both workflows after the change is green. Verify: `gh api` for both settings, and a link to the runs.

## Test seam

No test: settings of a hosted service, read back with `gh api`.

## Edge cases to pin

- A deleted secret cannot be read back. A secret without the owner's word stays.
- An action that is used only inside another action counts too, and needs a place on the list.

## Scope

Owns: settings/actions.
Touches shared: none. No file of the repository changes.
Out of scope: the ruleset, secret scanning and the variable `CI_ALL_SYSTEMS` (16).

## Open questions

None.
