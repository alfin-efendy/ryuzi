---
id: f02-terminal-interaction/120
type: story
title: "A digit toggles an option of a several-choice question"
status: ready-for-agent
blocked_by: []
covers: [R65]
areas: [questions/digit-toggles]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 120: A digit toggles an option of a several-choice question

## Outcome

In a question that takes several answers, a digit checks or unchecks the option with that number. Demo path: let the model ask such a question and press `1` and `3`. Both options are checked and the focus has not moved. Press `1` again and the first is unchecked.

## Why

Ryuzi ignores digits in these questions, although the options are numbered and a digit answers a question with one choice. The reference toggles the option. The ledger already names this difference in R65. Evidence: answer 8 of the spec verdict in the third final review. Spec: f02-terminal-interaction R65.

## Interfaces

Consumes:
- `key` in `question.rs`, which handles a digit for a question with one choice (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `question-digit-toggles-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. `prompt-option-clicks-120x40.json` already records the digit `1` in its case `multi-submit-chosen`. Verify: the fixture gives the screen after each key and the submitted answer, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a question that takes several answers, when a digit with an option is pressed, then that option is toggled and the focus stays. The trace is `Ve` in `chunk-w66j2zem.js`. Verify: adapter tests replay AC1 with its cells.
- [ ] AC3 Given `0` or a digit above the last option, then nothing changes. The numbers of the option for other text and of the row for chatting do what AC1 shows. Verify: replay these cases.
- [ ] AC4 Given the focus in the text field for another answer, then a digit is text. Verify: replay that case and submit the text.
- [ ] AC5 A question with one choice and the Permission prompts handle digits as before. Verify: their existing tests pass unchanged.
- [ ] AC6 This ticket changes the terminal test target `terminal_questions`. `terminal_screen_reader`, `terminal_plan`, `terminal_default_renderer`, `terminal_composer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R65 in the ledger names the new tests and loses this gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- `1`, then `3`, then `1` again, and the submitted answer.
- The number of the option for other text, with the field empty and with text in it.
- The number of the row for chatting, `0` and `9`.
- A digit with the focus on another option and on the submit row.
- A digit typed in the text field.
- A digit in the second of two questions.
- `1` in a question that shows a preview, if such a question can take several answers.

## Scope

Owns: questions/digit-toggles.
Changes most: `key` in `question.rs`.
Touches shared: none.
Out of scope: digits in other dialogs (121).

## Hints (may be stale)

The digit branch of `key` has the condition `!multi`.

## Open questions

None.
