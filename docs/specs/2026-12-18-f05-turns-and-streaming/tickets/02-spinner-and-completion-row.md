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
- The test that compares `tests/fixtures/terminal/interactive-stream-endings-120x40.json` for the completion row of its `ending-redacted` variant, which 07 extends for the other three variants and the connection-lost row

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/turn-spinner-row-120x40.json`, when each of its variants (`stream-order`, `held-before-first-event`, `held-after-first-delta`) runs, then the timer suffix of the spinner row follows the fixture's `expected.timerRule` and `timedEffects.compared`: no suffix until 16 s without text, then `({s}s)`, `({m}m {s}s)` from a minute on, and `({s}s · ↓ N tokens)` once a text delta has arrived, with N the streamed length divided by 4 and rounded; nothing of the reply is drawn before `content_block_stop`. The glyph, the verb and the tip row are F02's and are not compared. Verify: a test at the interactive seam compares the fixture, advancing a test clock over the recorded holds instead of waiting for them.
- [ ] AC2 Given the `ending-redacted` variant of `tests/fixtures/terminal/interactive-stream-endings-120x40.json`, when its stream completes, then row 8 is `● ENDING_PART` and row 10 is the completion row `✻ <verb> for 0s · done <clock>`, with any past verb of the spinner's list and the time of day as the clock. The other three variants draw an error row or a re-sent reply, not this completion row, and belong to 07. Verify: a test at the interactive seam compares the fixture.
- [ ] AC3 The reference's behaviour for a Turn with `showTurnDuration` set to false, set to true and unset, at 120x40, is recorded as a fixture beside the existing ones. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC4 Given each recorded value of `showTurnDuration` in the user settings, when a Turn completes, then the screen equals the recording, whether it shows the completion row or leaves it out. Verify: a test at the interactive seam compares the fixture.
- [ ] AC5 Given a Turn with a permission prompt in it (a `Write` call in the default mode, answered after the hold that the recording uses), when the Turn completes, then the completion row names the time the Turn worked without the time the prompt was open, as the reference does. Verify: a test at the interactive seam compares a new fixture of the reference, recorded through the same harness as AC3, with the time of the hold advanced on a test clock; the pull request names the recording steps and the reference build used.
- [ ] AC6 The ledger row of R2 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/spinner-row.
Touches shared: none.
Out of scope: the connection-lost row of a cut stream and the other three endings (07), and the drawing of a reply, the glyph, the verb and the tip row (F02).

## Hints (may be stale)

The existing tests are in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/tests/terminal_openai.rs`. The tests in `tests.rs` pass the time of each draw as an argument, so a test can pass a later instant.

## Open questions

None.
