---
id: f06-sessions-and-history/18
type: story
title: "--from-pr and --session-mirror"
status: ready-for-agent
blocked_by: []
covers: [R35, R36]
areas: [sessions/pr-and-mirror]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: --from-pr and --session-mirror

## Outcome

`--from-pr [value]` resumes the Session linked to a pull request by number or URL or picks from a list, and `--session-mirror` writes `transcript_mirror` records (f01/R44). Demo path: run each and compare with the recordings.

## Why

Nothing records `--from-pr` or `--session-mirror`, and Ryuzi shows the first in help only and parses the second. Spec: f06-sessions-and-history R35, R36.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `--from-pr` (number, URL, no value) and `--session-mirror` are recorded as fixtures. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given Sessions linked to a pull request, when `--from-pr` runs with each value form, then the Session opened, the list and the refusals equal the recordings. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given `--session-mirror`, when a Session writes journal entries, then the `transcript_mirror` records on stdout equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R35, R36 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider.

## Scope

Owns: sessions/pr-and-mirror.
Touches shared: the stream-json writer (f01/R44).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
