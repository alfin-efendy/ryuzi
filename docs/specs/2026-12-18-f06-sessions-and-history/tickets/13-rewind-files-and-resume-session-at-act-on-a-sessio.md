---
id: f06-sessions-and-history/13
type: story
title: "--rewind-files and --resume-session-at act on a Session"
status: ready-for-agent
blocked_by: []
covers: [R24, R25]
areas: [sessions/rewind-options]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: --rewind-files and --resume-session-at act on a Session

## Outcome

`--rewind-files <user-message-id>` restores the files and exits, and `--resume-session-at <message id>` reopens a Session cut after that entry, with `--resume-drops-turn` refusing a cut that is not the declared Turn. Demo path: run each and compare with the recordings.

## Why

Nothing records `--rewind-files`, `--resume-session-at` or `--resume-drops-turn`, and Ryuzi only parses them. Spec: f06-sessions-and-history R24, R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `--rewind-files`, `--resume-session-at` and `--resume-drops-turn` (accepted and refused cuts) are recorded as fixtures. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a Session with file edits, when `--resume <id> --rewind-files <message id>` runs, then the files, stdout, stderr and exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given a Session, when `--resume-session-at <id>` runs with and without `--resume-drops-turn`, then the history sent and the refusal equal the recordings. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger rows of R24, R25 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider.

## Scope

Owns: sessions/rewind-options.
Touches shared: the file snapshots of F08.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
