---
id: f09-settings-and-policy/23
type: story
title: "The block-outside-directories keys refuse reads and writes in every mode"
status: ready-for-agent
blocked_by: []
covers: [R45]
areas: [directories/block-outside]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: The block-outside-directories keys refuse reads and writes in every mode

## Outcome

`permissions.blockReadsOutsideWorkingDirectories` and `permissions.blockWritesOutsideWorkingDirectories` refuse file-tool reads or writes outside the working directories in every permission mode, and no allow rule lifts them. Demo path: set each key and call a file tool on a path outside, in each mode.

## Why

Nothing records these keys, and Ryuzi reads neither. Spec: f09-settings-and-policy R45.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's two block keys in each permission mode, with an allow rule for the path are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each key, when a file tool targets a path outside the working directories, then the call is refused as the recording says in every mode, even with an allow rule. Verify: a test at the print seam compares the fixture.
- [ ] AC3 The ledger row of R45 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: directories/block-outside.
Touches shared: none.
Out of scope: The permission modes (F08).

## Open questions

None.
