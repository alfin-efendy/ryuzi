---
id: f05-turns-and-streaming/12
type: story
title: "Esc during a stream and before the first delta match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R17, R18]
areas: [turn/esc-stream]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Esc during a stream and before the first delta match their fixtures

## Outcome

Esc during an interactive stream commits the partial reply with the interruption row. Esc before the first delta, or during a retry wait, withdraws the Turn. Both match the six recorded fixtures. Demo path: run the new terminal tests and see each recorded frame pass.

## Why

Six fixtures are compared by no test. Spec: f05-turns-and-streaming R17, R18.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/esc-interrupt-then-second-prompt-120x40.json`, when Esc ends a stream and a second prompt follows, then the frames and the second request (partial text and `[Request interrupted by user]`) equal the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/esc-with-draft-120x40.json` and `tests/fixtures/terminal/escape-menu-open-120x40.json`, when Esc is pressed with a draft or with a menu open, then the frames equal the recordings. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC3 Given `tests/fixtures/terminal/escape-before-delta-120x40.json`, `tests/fixtures/terminal/esc-early-reset-waits-120x40.json` and `tests/fixtures/terminal/draft-escape-120x40.json`, when Esc is pressed before the first delta, after an early reset or over a draft, then the Turn is withdrawn, the prompt returns to the composer and the frames equal the recordings. Verify: a test at the interactive seam compares the three fixtures.
- [ ] AC4 Given a withdrawn Turn, when the prompt is sent again, then the request is byte-identical to the first. Verify: the same tests compare the two requests the mock Provider received.
- [ ] AC5 The ledger rows of R17 and R18 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/esc-stream.
Touches shared: none.
Out of scope: Esc during a running tool (13), queued prompts (14) and the Esc key binding (F02).

## Hints (may be stale)

The existing tests are in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/tests/terminal_retry.rs`.

## Open questions

None.
