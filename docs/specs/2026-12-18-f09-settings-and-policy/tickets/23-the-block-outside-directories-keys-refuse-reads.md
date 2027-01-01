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

Nothing records these keys, and Ryuzi reads neither. Today an allow rule or a permission mode such as `bypassPermissions` lets a file tool reach a path outside the working directories. Spec: f09-settings-and-policy R45.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 37 builds on it):
- `the two block keys, read from the settings sources`

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's two keys, taken through the stock harness (print mode, against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home). The cases cover, for each key, the file tools of its family (reads: Read, Grep, Glob; writes: Write, Edit, NotebookEdit) on a path outside the working directories and on a path inside them, in each of the permission modes Ryuzi offers (`default`, `acceptEdits`, `plan`, `dontAsk`, `bypassPermissions`; ADR 0025), each with and without an allow rule for the outside path. They also cover a folder named by `--add-dir`, the key set in the user file, in the project file and in the local file, and a Read of the running Session's own saved tool results under the reads key (ADR 0025, amended 2026-12-17, which marks the comparator's handling of that read as not measured). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `permissions.blockReadsOutsideWorkingDirectories` true, when Read, Grep or Glob targets a path outside the working directories, then the call is refused with the text of the recording in each mode, also with an allow rule for that path, and a path inside the working directories (a `--add-dir` folder included) is answered as with the key off. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `permissions.blockWritesOutsideWorkingDirectories` true, when Write, Edit or NotebookEdit targets a path outside the working directories, then the call is refused with the text of the recording in each mode, also with an allow rule for that path, and a path inside is answered as with the key off. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given either key true in only one of the user, project or local files, then it applies, and a source that sets it to false does not lift it, as the recording says; the reference's schema text states "true in any settings source wins" (chunk-w5hzhzjk.js: "blockReadsOutsideWorkingDirectories:M().optional().describe('Refuse file-tool reads"). Verify: a test at the print seam compares the fixture.
- [ ] AC5 Given the reads key true, when a Read targets a file in the running Session's own saved tool results, then it is answered as the recording says, in every permission mode. Verify: a test at the print seam compares the fixture. If the recording differs from what ADR 0025's amendment of 2026-12-17 says for that read, the pull request states the difference and leaves the ADR to the owner.
- [ ] AC6 The ledger row of R45 in `ledger.md` has the state `partial` with the new tests as proof and a gap that names what 37 builds. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Edge cases to pin

- A symbolic link or a `..` segment that leads out of a working directory.
- An allow rule that names the outside path exactly, and one that names its folder with `**`.

## Scope

Owns: directories/block-outside.
Touches shared: none.
Out of scope: The permission modes (F08). The launcher-only keys `blockFileToolReadsOutsideWorkingDirectories` and `blockReadsExemptPaths` (R46). The effects of the two keys beyond the file tools' reads and writes outside the working directories (37): the reads key's hold on shell commands, and the writes key's refusal of writes to settings files and its removal of the worktree tools.

## Hints (may be stale)

The reference's text for both keys is in chunk-w5hzhzjk.js, in the permissions part of the settings schema. Ryuzi's schema key list is in `crates/ryuzi-engine/src/adapters/output/settings.rs`.

## Open questions

None.
