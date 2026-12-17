---
id: f06-sessions-and-history/04
type: story
title: "Session ID and no-persistence refusals match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R6, R7]
areas: [sessions/refusals]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Session ID and no-persistence refusals match their fixtures

## Outcome

The refusals equal their recordings. Demo path: launch each refused combination in a pseudo-console and compare with `tests/fixtures/sessions/trusted-refusals-120x40.json` and `tests/fixtures/sessions/refusals-before-trust-120x40.json`.

## Why

The refusals of `--session-id` in a trusted shell and before the trust dialog, and of `--no-session-persistence` outside print mode, are compared by no test. Spec: f06-sessions-and-history R6, R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The recordings `tests/fixtures/sessions/trusted-refusals-120x40.json` and `tests/fixtures/sessions/refusals-before-trust-120x40.json` hold every refusal of R6 and R7 in the shell. Verify: manual: the fixtures exist and name the reference build.
- [ ] AC2 Given an ID in use, an invalid ID, or `--session-id` with `--continue` or `--resume` without `--fork-session`, when the shell launches (trusted, and before the trust dialog), then the grid and exit status equal the recordings. Verify: a test at the shell seam compares both fixtures.
- [ ] AC3 Given `--no-session-persistence` in the shell, when it launches, then the refusal equals the recording. Verify: a test at the shell seam compares `tests/fixtures/sessions/trusted-refusals-120x40.json`.
- [ ] AC4 The ledger rows of R6, R7 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/refusals.
Touches shared: none.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
