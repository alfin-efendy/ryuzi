---
id: f08-actions-and-tools/17
type: story
title: "Pending prompts, sub-agent calls and the waiting notice match the reference"
status: ready-for-agent
blocked_by: []
covers: [R38, R41, R42]
areas: [permission/pending]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: Pending prompts, sub-agent calls and the waiting notice match the reference

## Outcome

When a key is typed before a permission question is drawn, the screen shows `  Waiting for permission…` on row 35 until the question appears, as the reference does. Demo path: submit a prompt whose reply is a Write call, type `1` before the question draws, and compare the screen at that moment, and after the question draws, with the recording.

## Why

`tests/fixtures/authorization/keys-before-question-120x40.json` records the frame in its `draft` outcome, at the step `KEY_SENT`, and Ryuzi draws no such text. The test `keys_before_question` skips that step for this outcome. The other pending-call recordings (`batch-no-escape`, `batch-running-interrupt`, `question-with-dialog`, `max-tokens-tool`) and the sub-agent recordings (`subagent-bash-prompt`, `subagent-write-modes`) are compared already, and the ledger lists their tests as the proof of R38 and R41, so they are guards here. Spec: f08-actions-and-tools R38, R41, R42.

## Interfaces

Consumes (exists at this ticket's base):
- The permission question, the composer's held keys and the existing recordings' tests (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the `draft` outcome of `tests/fixtures/authorization/keys-before-question-120x40.json`, when the key is sent before the question is drawn, then rows 8 and 35 at `KEY_SENT` equal the recording (`● Write(race.txt)` and `  Waiting for permission…`), the question is drawn after it as the recording's `RACE_DECISION` and `AFTER_DRAW` show, and the rows of the recording's `question` screen replace the frame. Verify: a test at the shell seam compares the fixture, including the step `KEY_SENT` of that outcome.
- [ ] AC2 The ledger rows of R38 and R41 in `ledger.md` keep the state `delivered`, and the row of R42 has the state `partial` with a gap that names the two parts of R42 that other rows own: `CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS` (R43) and the reminder that the user has not heard from the Model (f05-turns-and-streaming 22). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. Guards, not criteria: the tests the ledger lists for R38 and R41 keep passing.

## Edge cases to pin

- The reference draws a second wording, `Waiting for your answer…` with a go-back chord, for a held question of the AskUserQuestion tool (`chunk-7efwbsvy.js`). No recording shows it, so it is not built here, and the ledger gap of R42 names it.

## Scope

Owns: permission/pending.
Touches shared: the shell's held-keys and pending-dialog logic.
Out of scope: launching a sub-agent (F12), a prompt forwarded to a remote client and the `CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS` variable, which only changes how long a dialog forwarded to a remote client (and a held cross-session message) stays parked, and leaves local prompts as they are (25 and spec D12). Also out of scope: the reminder to the Model that the user has not heard from it in a while, which is the silent-turn reminder of f05-turns-and-streaming 22.

## Open questions

None.
