---
id: f08-actions-and-tools/18
type: story
title: "File checkpoints follow their settings and variables"
status: ready-for-agent
blocked_by: []
covers: [R45]
areas: [checkpoints]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: File checkpoints follow their settings and variables

## Outcome

Files are snapshotted before an edit unless `fileCheckpointingEnabled` or the checkpoint variables turn it off. Demo path: edit a file with each switch and compare the snapshots on disk with the recording.

## Why

`fileCheckpointingEnabled` and the checkpoint variables are neither measured nor read. Spec: f08-actions-and-tools R45.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `fileCheckpointingEnabled` and the checkpoint variables is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each switch and an edit, then the snapshot is made or not as recorded. Verify: a test at the print seam observes the files and the journal.
- [ ] AC3 The ledger row of R45 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: checkpoints.
Touches shared: none.
Out of scope: `/rewind` and the restore (F06).

## Open questions

None.
