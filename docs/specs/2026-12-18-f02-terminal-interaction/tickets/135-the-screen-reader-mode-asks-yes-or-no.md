---
id: f02-terminal-interaction/135
type: story
title: "The screen-reader mode asks yes or no"
status: ready-for-agent
blocked_by: [130]
covers: [R40]
areas: [screen-reader/yes-no-dialogs]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 135: The screen-reader mode asks yes or no

## Outcome

With a screen reader a dialog that only asks yes or no is answered with `y` or `n` and Enter. Demo path: start `ryuzi --ax-screen-reader`, change the Model with `/model` during a Session and answer the confirmation. It reads `y.` and `n.` with their options, then `Enter y/n:`.

## Why

In the reference's source these dialogs wait for Enter in this mode, so a slip can be corrected. In Ryuzi one digit answers the offer of the fullscreen renderer at once. The risk is high because one of the dialogs trusts a directory. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes:
- Every answer of `/permissions` that takes a click records its cells in `Options`. (from 130)
- The y/n prompt on the review page of a question, in `question.rs` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `screen-reader-yes-no-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the lines after each key, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given the confirmation of a Model switch, the trust question for a directory or the offer of the fullscreen renderer, then the mode reads and answers it as AC1 records it. In the trace, `Ts` in `chunk-5evxgd5d.js` hands the dialog to `U4i` in `chunk-yvcsrpsf.js`. That prompt reads the two options with `y.` and `n.`, then `Enter y/n:`. Verify: adapter tests replay each dialog.
- [ ] AC3 The prompt takes `y`, `yes`, `n` and `no` in any case, with Enter. Any other answer reads `Answer y or n.` and asks again, Backspace takes back a character, and Esc declines. Each follows AC1. Verify: a table test of the answers.
- [ ] AC4 Text pasted at the prompt clears the typed answer and answers nothing, as the source does. This also holds on the review page of a question, where Ryuzi ignores the paste today. Verify: a test for both.
- [ ] AC5 No key typed before the dialog appeared answers it. Verify: a test sends `y` and Enter before the trust question is drawn, and the directory stays untrusted.
- [ ] AC6 A dialog that AC1 shows as a numbered list in the reference stays one, and the decorated renderers stay the same. Verify: their existing tests pass unchanged.
- [ ] AC7 This ticket changes the terminal test target `terminal_screen_reader`. `terminal_renderer`, `terminal_model`, `terminal_questions`, `terminal_access` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC8 R40 in the ledger names the new tests, loses this part of its gap and names each dialog that AC1 could not reach. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository. The recordings start with `--ax-screen-reader`. The offer needs `CLAUDE_CODE_FORCE_FULLSCREEN_UPSELL` for the reference and `RYUZI_FORCE_FULLSCREEN_UPSELL` for Ryuzi.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- The confirmation of a Model switch, answered with `y`, `no`, an empty Enter and `x`.
- The trust question of `/add-dir` for a new directory, declined with Esc and with `n`.
- The questions of `/permissions` that delete a rule and remove a directory, read only.
- The offer of the fullscreen renderer, read and declined.
- A paste after a typed `y`.

## Scope

Owns: screen-reader/yes-no-dialogs.
Changes most: `panel_lines` in `reader.rs`.
Touches shared: `numbered_panel` in `conversation.rs`, the reader's keys in `shell.rs`, `permissions.rs`, and `question.rs` for the shared prompt.
Out of scope: permission and plan prompts and the exit dialog, which are numbered lists in the reference too.

## Hints (may be stale)

The answer line of the review page is written at about line 1086 of `question.rs`. The comment on `numbered_panel` names `U4i`.

## Open questions

None.
