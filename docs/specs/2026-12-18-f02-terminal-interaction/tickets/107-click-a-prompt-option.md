---
id: f02-terminal-interaction/107
type: story
title: "Choose an option of a question, permission or plan prompt with a click"
status: ready-for-agent
blocked_by: [106]
covers: [R22, R65]
areas: [screen/prompt-option-clicks]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 107: Choose an option of a question, permission or plan prompt with a click

## Outcome

A click on an option of a prompt that interrupts a Turn answers it as its number key does. A click that lands just as the prompt appears does nothing. Demo path: let the Model run a Bash command that asks, and click `2.` in the prompt.

## Why

`Frame::target` returns nothing under a panel, so a click on an option does nothing. Evidence: finding 7 of the second final review. The risk is high because a stray click would approve an Action. Spec: f02-terminal-interaction R22, R65.

## Interfaces

Consumes (exists at this ticket's base):
- `Shell::mouse` with the release order of 106: a selection first, then a link, then a target.
- The prompts of `question.rs`, `conversation/permission_rows.rs` and `plan.rs`, their rows from `Conversation::panel_rows`, and their number keys (existing).
- `tests/fixtures/authorization/prompt-digits-and-mode-cycle-120x40.json`, `tests/fixtures/authorization/ask-user-question-single-and-other-120x40.json`, `tests/fixtures/authorization/ask-user-question-three-questions-120x40.json` and `tests/fixtures/authorization/plan-dialog-no-auto-120x40.json` as controls for the keys (existing).

Produces (exact, because 108 builds on it):
- An open panel can say which of its options a screen cell belongs to, and `Shell::mouse` gives a click on that cell to the panel as the choice of that option. A click within the settle time of AC3 is dropped before it reaches the panel.

## Acceptance criteria

- [ ] AC1 Record `prompt-option-clicks-120x40.json` in `tests/fixtures/terminal/` first in fullscreen, one launch per case. Use the cases listed under Edge cases to pin. Verify: the fixture gives the rows, the focus, the inverse cells, the tool result and the requests after each click, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given each case of AC1, then the prompt answers, moves its focus or stays as recorded, and the Provider receives the recorded tool result. The trace is `Ba` in `chunk-mj5w9p1s.js`: a click chooses the option, a click on an option that takes text only focuses it, and a disabled option takes none. Verify: replay AC1 in `terminal_questions` and `terminal_selection`, and compare the requests in the mock's log.
- [ ] AC3 Given a click less than 300 ms after the prompt appeared, then it is dropped and answers nothing (`LVe` in `chunk-158yfgs5.js` with `PUs` from `chunk-jejvrp4j.js`). A second click that trails a press in the same row of a permission prompt follows `ZHs` in `chunk-158yfgs5.js`, as AC1 shows. Verify: adapter tests with a controlled clock at 299 ms and 300 ms for each of the three kinds of prompt.
- [ ] AC4 Given a click that approves a permission, then it does what the number key of that option does: the same grant, the same saved rule and the same transcript rows. A cell outside the options approves nothing. Verify: compare the state after a click and after the number key for every option of the Bash and Edit prompts. Click each cell of the prompt that belongs to no option.
- [ ] AC5 A drag over an option selects its text and chooses nothing. A selection made before the prompt opened stays, and a click clears it as recorded. Verify: `screen_selection_question`, `screen_selection_permission` and `ctrl_c_copies_a_selection_kept_under_the_question_dialog` pass unchanged. Replay the drag of AC1.
- [ ] AC6 A click on an option that is partly above the screen, wrapped over two rows or below a cut panel reaches the option that is drawn there. Verify: adapter tests with a prompt taller than the screen and a wrapped choice of `tests/fixtures/authorization/prompt-choice-wrap-120x40-80x24.json`.
- [ ] AC7 This ticket changes the terminal test targets `terminal_selection` and `terminal_questions`. `terminal_tool_rows`, `terminal_plan`, `terminal_sessions`, `terminal_screen_reader` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC8 R22 in the ledger names the new tests and keeps the part of 108. R65 names the click tests and what stays unmeasured: the hover of an option, a click on a question's tab, and a click that only brings the window to the front. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness, raw SGR reports and the loopback mock Provider (ADRs 0001 and 0083), and adapter tests with a controlled clock. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells and answers, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- The prompts: a Bash and an Edit permission prompt, a plan's exit prompt, a question with one choice, with several choices and with a preview, and the review page.
- In each prompt, the number, the label, the description row and the blank cells right of the label. Click them on the option that has the focus and on one that has not.
- The row between two options.
- `Other`, `Chat about this` and a plan's option that takes text.
- A row of a multiple-choice question, twice.
- A click 100 ms after the prompt appears, and one 500 ms after it.
- A double click, a drag over an option and a click with Ctrl.
- One click with `CLAUDE_CODE_DISABLE_MOUSE_CLICKS=1`, and one in classic.

## Scope

Owns: screen/prompt-option-clicks.
Changes most: `Shell::mouse` in `shell.rs` at the release, after 106.
Touches shared: `question.rs`, `conversation/permission_rows.rs`, `plan.rs` and `Conversation::panel_rows` in `conversation/panels.rs`.
Out of scope: the panels that a command opens (108), the hover of an option, screen-reader mode, and what an answer does.

## Hints (may be stale)

The rows of a prompt are plain strings, and `view.rs` cuts a panel that is taller than the screen. Let each prompt return its option rows beside its text, so that no code parses the drawn numbers.

## Open questions

None.
