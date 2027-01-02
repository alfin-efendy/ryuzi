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

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/settings/block-outside-directories-print.json holds both keys with their file tools, inside and outside, in the five modes, with and without allow rules, their sources, and the reads of the Session's saved tool results, and tests/fixtures/settings/block-outside-directories-120x40.json holds one Read and one Write in the shell, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given `permissions.blockReadsOutsideWorkingDirectories` true, when Read, Grep or Glob targets a path outside the working directories, then the call is refused with the text of the recording in each mode, also with an allow rule for that path, and a path inside the working directories (a `--add-dir` folder included) is answered as with the key off. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `permissions.blockWritesOutsideWorkingDirectories` true, when Write, Edit or NotebookEdit targets a path outside the working directories, then the call is refused with the text of the recording in each mode, also with an allow rule for that path, and a path inside is answered as with the key off. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given either key true in only one of the user, project or local files, then it applies, and a source that sets it to false does not lift it, as the recording says; the reference's schema text states "true in any settings source wins" (chunk-w5hzhzjk.js: "blockReadsOutsideWorkingDirectories:M().optional().describe('Refuse file-tool reads"). Verify: a test at the print seam compares the fixture.
- [ ] AC5 Given the reads key true, when a Read or a Grep targets a file in the running Session's own saved tool results, then it is answered with the file's content and no question, in every permission mode, as recorded (own-default-on and the four other modes). Verify: a test at the print seam compares the fixture. The recording differs from ADR 0025's amendment of 2026-12-17 in one point: the reference also reads the saved results of another Session of the same project without a question, with the key on and off. Ryuzi goes on asking about that folder (ADR 0025), so the cases that read it are compared for the Session's own folder only.
- [ ] AC6 The ledger row of R45 in `ledger.md` has the state `partial` with the new tests as proof and a gap that names what 37 builds. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Edge cases to pin

- A link or a `..` segment that leads out of a working directory is refused. For a link the text reads "<path> resolves through a symlink to <target>, which is outside <workspace>; …" (reads-tricks-on, writes-tricks-on, recorded with a directory junction).
- An allow rule that names the outside path exactly, and one that names its folder with `**`, lift nothing (reads-default-on-exact, writes-default-on-exact, and the `-allow` cases).
- The refusal comes before the answer of `plan` and `dontAsk`, and is listed in `permission_denials` (the `-on` cases).
- Under the writes key, the Session's plan file is written and edited, and a memory file is written. Another file in the plans folder and a file in the temporary folder are refused (planfile-on, internal-writes-*-on).
- Under the reads key, the Session's plan file and memory file are read, and the profile's settings.json is refused. A skill's file in the profile gets the answer that it gets with the key off in `default`, not the block (planfile-on, own-*).
- `Edit` outside gets the block also without a Read first. `NotebookEdit` without a Read first gets "File has not been read yet" (writes-default-on-unread).
- A Grep or Glob without a path is answered, and a Glob whose pattern names a folder outside is refused (reads-tricks-on).
- The value "true" as a string does not turn a key on (reads-source-string, writes-source-string).
- The shell shows no permission dialog for a refused call (shell-reads-on, shell-writes-on).

## Scope

Owns: directories/block-outside.
Touches shared: none.
Out of scope: The permission modes (F08). The launcher-only keys `blockFileToolReadsOutsideWorkingDirectories` and `blockReadsExemptPaths` (R46). The effects of the two keys beyond the file tools' reads and writes outside the working directories (37): the reads key's hold on shell commands, and the writes key's refusal of writes to settings files and its removal of the worktree tools.

## Hints (may be stale)

The reference's text for both keys is in chunk-w5hzhzjk.js, in the permissions part of the settings schema. Ryuzi's schema key list is in `crates/ryuzi-engine/src/adapters/output/settings.rs`.

## Open questions

None.
