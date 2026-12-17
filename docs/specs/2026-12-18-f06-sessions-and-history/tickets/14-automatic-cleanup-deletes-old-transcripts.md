---
id: f06-sessions-and-history/14
type: story
title: "Automatic cleanup deletes old transcripts"
status: ready-for-agent
blocked_by: []
covers: [R26]
areas: [sessions/retention]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Automatic cleanup deletes old transcripts

## Outcome

Transcripts older than `cleanupPeriodDays` (default 30, minimum 1) are deleted, `.last-cleanup` records the last run, and a non-interactive run collects its own transcripts. Demo path: age three journals, start Ryuzi and see which remain.

## Why

Ryuzi accepts `cleanupPeriodDays` and deletes no transcript. Spec: f06-sessions-and-history R26.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's cleanup (default, the setting, `.last-cleanup`, a non-interactive run) is recorded as a fixture on a copied profile with aged files. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given journals older and newer than the period, when Ryuzi starts, then the old ones are deleted, the new ones kept and `.last-cleanup` written as recorded. Verify: a test at the executable seam compares the profile tree with the fixture.
- [ ] AC3 Given a non-interactive run, when it ends, then it collects its own transcripts as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger row of R26 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider.

## Scope

Owns: sessions/retention.
Touches shared: the settings reader (F09).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
