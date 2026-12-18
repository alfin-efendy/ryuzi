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

In the shell, files are snapshotted before an edit unless `fileCheckpointingEnabled` is `false` or `RYUZI_DISABLE_FILE_CHECKPOINTING` is set. In a print run nothing is snapshotted unless `RYUZI_ENABLE_SDK_FILE_CHECKPOINTING` is set, and `RYUZI_DISABLE_FILE_CHECKPOINTING` wins over it. Demo path: edit a file with each switch in the shell and in a print run, and compare the snapshots on disk and the journal with the recordings.

## Why

`fileCheckpointingEnabled` and the two variables are neither measured nor read. The recordings of print runs already show that a plain print run leaves no `file-history` folder, and a test guards that. By the reference's code, the setting acts only in the shell: a print run asks the variables alone. Spec: f08-actions-and-tools R45.

## Interfaces

Consumes (exists at this ticket's base):
- The snapshot before an edit and the backups it keeps, as `/rewind` reads them (existing).
- The settings sources and their reader (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `fileCheckpointingEnabled`, `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING` and `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING` are recorded as fixtures, with the harness of `stock/TASK-HEADER.md`. The edit is one Edit call on a file the Session read, and each case shows the files under the profile's `file-history` folder and the `file-history-snapshot` records in the Session journal. The print cases are (a) no switch, (b) the enable variable set to each of `1`, `true`, `0`, `false` and the empty string, (c) the enable variable set together with the disable variable. The shell cases, with `--permission-mode acceptEdits`, are (d) no switch, (e) `fileCheckpointingEnabled` `true` and `false` in the user settings, (f) `false` in the working folder's local settings, (g) the disable variable. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each print case, then the snapshot is made or not as recorded, with no snapshot for (a) and with `RYUZI_DISABLE_FILE_CHECKPOINTING` winning in (c). Verify: a test at the print seam observes the profile's files and the journal, setting the variables under their `RYUZI_` names (ADR 0004).
- [ ] AC3 Given each shell case, then the snapshot is made or not as recorded, with a snapshot for (d). Verify: a test at the shell seam observes the profile's files and the journal.
- [ ] AC4 The ledger row of R45 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the files left on disk and the journal, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out, observed through the same files. Guard, not a criterion: `print_edit_keeps_no_rewind_backups_or_records` keeps passing.

## Edge cases to pin

- By the reference's code, a `fileCheckpointingEnabled` of `false` in any settings source, the managed one included, turns checkpointing off for the rest of the process. The harness cannot record managed settings (ADR 0078), so only the user and local sources are recorded.

## Scope

Owns: checkpoints.
Touches shared: the settings reader (one key).
Out of scope: `/rewind` and the restore (F06).

## Open questions

None.
