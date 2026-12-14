# P52 AskUserQuestion: what the comparator does

Evidence `57ad5dcb-2a87-48d1-a91d-622bc1302030`. Comparator 2.1.337, offline, mock Provider, 120x40, one run per case. The fixtures record the comparator only; every dialog page is in their steps.

## Scenario 1: single choice, Other, then an unrelated approval

Fixture: `fixtures/authorization/ask-user-question-single-and-other-120x40.json`.

- A lone single-choice question submits on Enter. Result: `Your questions have been answered: "Which color?"="Blue". You can now continue with these answers in mind.`
- Other is the row after the options; typed text and Enter submit. The result then has another frame: `The user answered: "Which color?"="Green". Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say.`
- A Bash call right after the answer still opens its own approval dialog.

## Scenario 2: three questions, one multi-select, review

Fixture: `fixtures/authorization/ask-user-question-three-questions-120x40.json`.

- Enter answers and advances; Space toggles a multi-select row; Right moves between pages and to the review page, which warns `Some questions are unanswered`; Enter submits.
- Result: `"Which color?"="Red", "Which parts?"="A, C"`. The unanswered question is left out.

## Scenario 3: Escape and `Chat about this`

Fixture: `fixtures/authorization/ask-user-question-stopped-120x40.json`.

- Escape on the second question ends the Turn with no request; the next prompt carries the plain rejection text (`The user doesn't want to proceed with this tool use. ... STOP what you are doing and wait for the user to tell you how to proceed.`, `is_error`). The first question's answer is dropped.
- `Chat about this` (row 4) sends a request at once: rejection sentence ending `To tell you how to proceed, the user said:` and then `The user wants to clarify these questions.` with the questions. The Model replies; the next prompt is an ordinary Turn.

## Scenario 5: previews and notes

Fixture: `fixtures/authorization/ask-user-question-preview-notes-120x40.json`.

- With previews the focused option's preview is shown (rows in the fixture); `n` opens a notes field.
- Result: `The user answered: "Which layout?"="Grid" selected preview:` + the preview text + ` notes: note one.` + the "Read the answers carefully" sentence.

## Scenario 6: invalid input and modes

Fixture: `fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json`.

- No question, one option, duplicate labels: each an `InputValidationError` tool result without a dialog (three different texts, exact in the fixture).
- Plan mode and bypassPermissions mode show the dialog and return the ordinary answer. dontAsk mode shows no dialog and denies: `Permission to use AskUserQuestion has been denied because Claude Code is running in don't ask mode. ...`

## Scenario 4, one part: plain `-p`

Fixture: `fixtures/authorization/ask-user-question-print.json`.

- Print mode does not offer the tool; a call is answered `Error: No such tool available: AskUserQuestion. AskUserQuestion is disabled for this session, in subagents as well as here.` and the run continues.

## Unmeasured

- Ctrl+C, Cancel on the review page, a delayed key, resume of an interrupted Session; 60x20; timeouts; HTML previews; multi-select with previews; over-long previews.
- stream-json input and the permission-prompt tool; `denyInsteadOfPrompting`; sub-agents; the extended schema.
- Going back to edit an earlier page (the run moved forward only).
- Agreement between runs: each case ran once.
