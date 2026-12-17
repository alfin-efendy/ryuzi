---
id: f09-settings-and-policy/20
type: story
title: "The start-up question for --add-dir wraps as recorded"
status: ready-for-agent
blocked_by: []
covers: [R42]
areas: [directories/start-up]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: The start-up question for --add-dir wraps as recorded

## Outcome

The start-up question for `--add-dir` wraps under a 48-character root as the recording shows. Demo path: start the shell with `--add-dir` under such a root and compare the frame.

## Why

The `adddir-no-48` case of `additional-directories-settings-120x40.json` is compared by no test. Spec: f09-settings-and-policy R42.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a 48-character root and `--add-dir`, when the shell starts, then the question's frames equal the `adddir-no-48` case of `tests/fixtures/settings/additional-directories-settings-120x40.json`. Verify: a test at the shell seam compares the fixture.
- [ ] AC2 The ledger row of R42 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: directories/start-up.
Touches shared: none.
Out of scope: `/add-dir` (21).

## Open questions

None.
