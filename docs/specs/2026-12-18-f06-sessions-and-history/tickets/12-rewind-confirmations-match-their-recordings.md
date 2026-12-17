---
id: f06-sessions-and-history/12
type: story
title: "Rewind confirmations match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R22, R23]
areas: [sessions/rewind-choices]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Rewind confirmations match their recordings

## Outcome

The rewind confirmation takes its digit choices and offers only the choices the reference offers when snapshots are off. Demo path: run `/rewind` with snapshots on and off and compare with the fixtures.

## Why

The digit choices of the summarize confirmation are compared by no test, and the choices when snapshots are turned off (F08's switches) are recorded nowhere. Spec: f06-sessions-and-history R22, R23.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's rewind confirmation with file snapshots turned off is recorded, beside `tests/fixtures/sessions/rewind-summarize-digits-120x40.json`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the summarize confirmation, when each digit is pressed, then the grid and the history equal the recording. Verify: a test at the shell seam compares `tests/fixtures/sessions/rewind-summarize-digits-120x40.json`.
- [ ] AC3 Given snapshots turned off, when `/rewind` is confirmed, then only the conversation choice is offered and the grid equals the recording. Verify: a test at the shell seam compares the new fixture.
- [ ] AC4 The ledger rows of R22, R23 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/rewind-choices.
Touches shared: the snapshot switches of F08.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
