---
id: f08-actions-and-tools/23
type: story
title: "The REPL tool runs JavaScript in REPL mode"
status: ready-for-agent
blocked_by: []
covers: [R53]
areas: [tools/repl]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: The REPL tool runs JavaScript in REPL mode

## Outcome

With REPL mode turned on by `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` and its opt-in, the REPL tool runs JavaScript with programmatic access to the other tools. Demo path: run a script that calls Read in a print run with the mode on and compare the result with the recording.

## Why

Nothing records the REPL tool or REPL mode, and Ryuzi has none. Spec: f08-actions-and-tools R53.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's REPL tool, REPL mode and its opt-in is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given REPL mode is off, then the REPL tool is not offered. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given REPL mode is on and a script that calls another tool, then the result, the nested call's decision and the records equal the recording. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger row of R53 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/repl.
Touches shared: the tool registry (one entry).
Out of scope: the other tools' own rows.

## Open questions

None.
