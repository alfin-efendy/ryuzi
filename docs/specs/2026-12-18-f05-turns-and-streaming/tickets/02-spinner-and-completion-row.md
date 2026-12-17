---
id: f05-turns-and-streaming/02
type: story
title: "The spinner row and the completion row match their fixtures and showTurnDuration"
status: ready-for-agent
blocked_by: []
covers: [R2]
areas: [turn/spinner-row]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The spinner row and the completion row match their fixtures and showTurnDuration

## Outcome

The spinner row and the completion row of an interactive Turn equal the recorded frames, and the `showTurnDuration` setting turns the completion row off as the reference does. Demo path: run the new terminal test and see each recorded frame pass.

## Why

Two fixtures are compared by no test, and Ryuzi accepts `showTurnDuration` without effect. Spec: f05-turns-and-streaming R2.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 07 builds on it):
- The test that compares `tests/fixtures/terminal/interactive-stream-endings-120x40.json` for the completion row, which 07 extends for the connection-lost row

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/turn-spinner-row-120x40.json`, when the recorded Turn runs, then every recorded frame of the spinner row (elapsed seconds, token estimate) equals the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/interactive-stream-endings-120x40.json`, when each recorded ending runs, then the completion row that replaces the spinner row equals the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC3 The reference's behaviour for a Turn with `showTurnDuration` set to false, at 120x40 is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given `showTurnDuration` set to false, when a Turn completes, then no completion row is drawn, as recorded; given it unset, the row is drawn. Verify: a test at the interactive seam compares the fixture.
- [ ] AC5 Given a Turn with a permission prompt in it, when the Turn completes, then the completion row names the time the Turn worked without the time the prompt was open, as the reference does. Verify: a test at the interactive seam compares a new recording of the reference, made by the measuring rules of `AGENTS.md`.
- [ ] AC6 The ledger row of R2 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/spinner-row.
Touches shared: none.
Out of scope: the connection-lost row of a cut stream (07) and the drawing of a reply (F02).

## Hints (may be stale)

The existing tests are in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/tests/terminal_openai.rs`.

## Open questions

None.
