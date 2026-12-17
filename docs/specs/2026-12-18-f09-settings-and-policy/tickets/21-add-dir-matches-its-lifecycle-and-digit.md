---
id: f09-settings-and-policy/21
type: story
title: "/add-dir matches its lifecycle and digit recordings"
status: ready-for-agent
blocked_by: []
covers: [R43]
areas: [directories/add-dir-command]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: /add-dir matches its lifecycle and digit recordings

## Outcome

`/add-dir` follows the lifecycle and digit recordings, and the environment update after a grant to a folder that is already a working directory is as the reference does it. Demo path: run each case and compare the frames, files and the next request.

## Why

`add-dir-lifecycle-120x40-and-print.json` and `add-dir-confirm-digits-120x40.json` are compared by no test, and the environment update after such a grant is unmeasured. Spec: f09-settings-and-policy R43.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's environment update after a grant to a folder that is already a working directory, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each case of `tests/fixtures/settings/add-dir-lifecycle-120x40-and-print.json` and `tests/fixtures/settings/add-dir-confirm-digits-120x40.json`, then the frames, the files and the print refusal equal the recordings. Verify: a test at each seam compares the fixtures.
- [ ] AC3 The ledger row of R43 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: directories/add-dir-command.
Touches shared: none.
Out of scope: The Workspace tab (22).

## Open questions

None.
