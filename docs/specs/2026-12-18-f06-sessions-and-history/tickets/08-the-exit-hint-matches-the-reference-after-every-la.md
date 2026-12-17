---
id: f06-sessions-and-history/08
type: story
title: "The exit hint matches the reference after every launch"
status: ready-for-agent
blocked_by: []
covers: [R15]
areas: [sessions/exit-hint]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The exit hint matches the reference after every launch

## Outcome

The resume hint on exit equals the recordings, including its dim cells and the variables that change it. Demo path: exit after each launch kind and compare with the fixtures.

## Why

The hint after command-only launches, its dim cells, the options it keeps after a reopen and the two hint variables are compared by no test. Spec: f06-sessions-and-history R15.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The recordings `tests/fixtures/sessions/command-only-exits-120x40.json`, `tests/fixtures/sessions/hint-cell-attributes-120x40.json`, `tests/fixtures/sessions/resume-hint-options-120x40.json` and `tests/fixtures/sessions/resume-hint-reopen-120x40.json` exist. Verify: manual: the fixtures exist and name the reference build.
- [ ] AC2 Given each launch of the recordings (command-only, with options, after a reopen), when the shell exits, then the hint text, its dim cells and the repeated options equal the recording. Verify: a test at the shell seam compares the four fixtures.
- [ ] AC3 Given each of the two hint variables set, when the shell exits, then the hint follows the recording. Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 The ledger row of R15 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/exit-hint.
Touches shared: none.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
