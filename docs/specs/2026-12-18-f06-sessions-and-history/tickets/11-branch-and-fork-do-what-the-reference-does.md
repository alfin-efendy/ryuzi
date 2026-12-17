---
id: f06-sessions-and-history/11
type: story
title: "/branch and /fork do what the reference does"
status: ready-for-agent
blocked_by: []
covers: [R20, R21]
areas: [sessions/branch-fork]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: /branch and /fork do what the reference does

## Outcome

`/branch [name]` branches the conversation at this point, and `/fork` copies it into a new background Session. Demo path: run each and compare with its recording.

## Why

Nothing records what `/branch` or `/fork` does, and Ryuzi lists both and does nothing on Enter. R21's background Session runs under F12. Spec: f06-sessions-and-history R20, R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/branch`, `/branch <name>` and `/fork` are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a conversation, when `/branch` and `/branch <name>` run, then the journal and the grid equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 Given a conversation, when `/fork` runs, then the copy is a new background Session, the current Session keeps working, and the journal and the grid equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger rows of R20, R21 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/branch-fork.
Touches shared: the background Session rules of F12.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
