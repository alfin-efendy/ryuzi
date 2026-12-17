---
id: f06-sessions-and-history/07
type: story
title: "Reopen after an Esc interrupt or a refused call, and keep a refused prompt"
status: ready-for-agent
blocked_by: []
covers: [R12, R14]
areas: [sessions/reopen-recovery]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: Reopen after an Esc interrupt or a refused call, and keep a refused prompt

## Outcome

A Session reopened after an Esc interrupt, a refused call or a refused prompt sends the history the reference sends. Demo path: run each case, reopen it, and compare with the fixtures.

## Why

The reopen after a refused call is compared by no test, no test at the executable's seam reopens the Esc case, and Ryuzi keeps no refused prompt in the Session. Spec: f06-sessions-and-history R12, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 `tests/fixtures/sessions/tty-reopen-refused-call-120x40.json`, `tests/fixtures/sessions/esc-interrupt-resume-120x40.json`, `tests/fixtures/sessions/print-first-without-key.json`, `tests/fixtures/sessions/print-resume-without-key.json` and `tests/fixtures/sessions/tty-first-without-key-120x40.json` exist and name the reference build. Verify: manual: the fixtures exist.
- [ ] AC2 Given an Action refused at its prompt, when the Session is reopened, then the request sent and the grid equal the recording. Verify: a test at the shell seam compares `tests/fixtures/sessions/tty-reopen-refused-call-120x40.json`.
- [ ] AC3 Given a Turn interrupted with Esc, when the Session is reopened at the executable's seam, then the request sent equals the recording. Verify: a test at the executable seam compares `tests/fixtures/sessions/esc-interrupt-resume-120x40.json`.
- [ ] AC4 Given a prompt refused before transport (no key), when the next request is answered, then the refused prompts are sent before the new one, and a launch whose only prompt was refused keeps a transcript and prints the resume hint. Verify: tests at the executable and shell seams compare the three no-key fixtures.
- [ ] AC5 The ledger rows of R12, R14 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/reopen-recovery.
Touches shared: the journal (ticket 02) and the no-key refusal (F04).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
