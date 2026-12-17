---
id: f10-extensions-and-hooks/33
type: story
title: "plugin install covers all scopes and options and its fixtures"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [plugins/install]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: plugin install covers all scopes and options and its fixtures

## Outcome

`plugin install` installs at user, project and local scope with the recorded options, reads the cache variables and matches the entry refusals. Demo path: install a plugin at `--scope local` and read the cache folder.

## Why

The local scope and the other options are refused, the cache variables are not read, and six fixtures are named by no test. Spec: f10-extensions-and-hooks R58.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the local scope and the options other than `--scope`, then `plugin install` accepts them as recorded. Verify: a test at AS1 per option.
- [ ] AC2 Given the cache variables, then the cache folders move. Verify: a test at AS1.
- [ ] AC3 Given the six cases of `tests/fixtures/extensions/plugin-install-entry-refusals-print.json`, then each is compared, including `entry-bad-name` and `entry-bare-with-root`. Verify: the entry test covers all six.
- [ ] AC4 Given `tests/fixtures/extensions/plugin-marketplace-install-versions-print.json`, `tests/fixtures/extensions/plugin-install-operands-print.json`, `tests/fixtures/extensions/plugin-cache-name-forms-print.json`, `tests/fixtures/extensions/plugin-marketplace-entry-paths-print.json` and `tests/fixtures/extensions/plugin-install-setting-values-print.json`, then tests name and compare them. Verify: `cargo test` names all five.
- [ ] AC5 The ledger row of R58 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the cache and settings files.

## Scope

Owns: plugins/install.
Touches shared: none.
Out of scope: Enabling, disabling and removing an installed plugin (34, 35).

## Open questions

None.
