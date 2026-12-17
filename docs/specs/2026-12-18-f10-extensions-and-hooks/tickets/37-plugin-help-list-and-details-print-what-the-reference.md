---
id: f10-extensions-and-hooks/37
type: story
title: "plugin help, list and details print what the reference prints"
status: ready-for-agent
blocked_by: []
covers: [R62]
areas: [plugins/list-and-details]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: plugin help, list and details print what the reference prints

## Outcome

`plugin` prints its help, and `plugin list` and `plugin details` list the installed plugins and show one. Demo path: run `plugin list` after an install.

## Why

Nothing records the help, `plugin list` or `plugin details`, and Ryuzi answers the last two as unsupported. Spec: f10-extensions-and-hooks R62.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin` help, `plugin list` and `plugin details` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `plugin` and its alias `plugins`, then the help equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given installed plugins, then `plugin list` and `plugin details` equal their recordings. Verify: a test per form at AS1.
- [ ] AC4 The ledger row of R62 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr and the exit status.

## Scope

Owns: plugins/list-and-details.
Touches shared: none.
Out of scope: The other `plugin` forms (31 to 39).

## Open questions

None.
