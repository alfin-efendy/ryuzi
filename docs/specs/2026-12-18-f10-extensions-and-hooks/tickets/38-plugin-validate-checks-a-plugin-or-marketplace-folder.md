---
id: f10-extensions-and-hooks/38
type: story
title: "plugin validate checks a plugin or marketplace folder"
status: ready-for-agent
blocked_by: []
covers: [R63]
areas: [plugins/validate]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: plugin validate checks a plugin or marketplace folder

## Outcome

`plugin validate` checks a plugin or marketplace folder and reports errors and warnings, as JSON with `--json`. Demo path: run `plugin validate --json` on a folder with a broken manifest.

## Why

Nothing records `plugin validate`, and Ryuzi answers it as unsupported. Spec: f10-extensions-and-hooks R63.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin validate` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given valid and invalid plugin and marketplace folders, then the messages, the exit status and the `--json` output equal the recordings. Verify: a test at AS1 compares the fixtures.
- [ ] AC3 The ledger row of R63 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr and the exit status.

## Scope

Owns: plugins/validate.
Touches shared: none.
Out of scope: The manifest checks at load (27).

## Open questions

None.
