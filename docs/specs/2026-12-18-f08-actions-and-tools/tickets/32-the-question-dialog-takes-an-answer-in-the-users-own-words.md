---
id: f08-actions-and-tools/32
type: story
title: "The question dialog takes an answer in the user's own words"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [tools/question-dialog]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: The question dialog takes an answer in the user's own words

## Outcome

The Model's question has no previews and no "Chat about this" row. Typing on any option answers in the user's own words, Escape moves the typed text to the composer, and the calls that stand after the question in the same reply do not run. Demo path: ask a question in the shell, type on the second option, press Enter, and read the answer in the next request.

## Why

Ryuzi's dialog has the form of 2.1.337: the preview layout (`apps/cli/src/adapters/input/tui/question.rs`), the row "Chat about this", and the remaining calls of the reply run after the answer. Spec: f08-actions-and-tools R20.

- 2.1.339: "Removed option previews and the "Chat about this" row from Claude's questions in the terminal". The row's words have no hit in the strings of 2.1.358. The tool's input schema in 2.1.358 has no `preview` key, and a call that carries it is refused (tool-definition, preview).
- 2.1.339: type on any option to answer in your own words, and Escape moves what you typed to the prompt.
- 2.1.345: other actions that the Model had planned in the same reply no longer run after a question, and the Model decides again with the answer. The recording shows that this holds for the calls after the question. A call before it runs first (mixed-write-first).

[ADR 0041](../../../adr/0041-ask-and-approve-plans-without-the-hosted-check-or-auto-mode.md) keeps the question tool as the reference has it.

## Interfaces

Consumes (exists at this ticket's base):
- The question dialog, its review step and its answers in the next request (existing).
- The composer's draft (existing).
Produces (exact, because 08 builds on it):
- `the question dialog of 2.1.358, without previews and without the chat row`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/authorization/ask-user-question-typed-answer-120x40.json holds one question, one with several choices and three with their review, typed text with Enter and Escape, an input with `preview`, replies with other calls, and a draft in the composer, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given each question of the fixture, then the grid equals the recording, with no preview pane and no "Chat about this" row. Given an input whose options carry `preview`, also an empty one, then no dialog opens, and the call gets the recorded `InputValidationError` (preview, preview-one-option, preview-empty), also with `RYUZI_QUESTION_PREVIEW_FORMAT` set to `markdown` or `html` (preview-env-markdown, preview-env-html). The input schema equals the recording (tool-definition). Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given text typed on an option and Enter, then the next request carries the text as the recording carries it. The tool result starts with `The user answered:`, not with `Your questions have been answered:` (one-type-first). Given typed text and then a choice of an option on a question with one choice, then the answer is the option and the text is its note (one-typed-then-option, one-typed-away-digit). Verify: a test at the shell seam compares the request.
- [ ] AC4 Given typed text and Escape, then the question ends as recorded, and the text stands in the composer. Given Escape without text, then it ends as recorded. Verify: a test at the shell seam compares the grid and the request.
- [ ] AC5 Given a reply with a question and other calls, when the question is answered or declined, then the calls after the question do not run, their results are the recorded ones, and the next request goes out. Calls before the question run (mixed-write-first, mixed-read-first). Verify: a test at the shell seam reads the files and the request.
- [ ] AC6 The fixtures `tests/fixtures/authorization/ask-user-question-preview-notes-120x40.json`, `tests/fixtures/authorization/ask-user-question-digits-120x40.json`, `tests/fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json`, `tests/fixtures/authorization/ask-user-question-other-navigation-120x40.json` and `tests/fixtures/authorization/ask-user-question-stopped-120x40.json` record the older form. Each test that replays one either replays the new fixture, or keeps the steps that 2.1.358 did not change and names them. Verify: the pull request lists each such test and what it replays.
- [ ] AC7 The ledger row of R20 has the state `partial` with the new tests as proof and a gap that names only what 08 still builds. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the requests and the Session journal out, against the mock Provider.

## Edge cases to pin

- A word typed quickly, or pasted, on an option is text and not a key (33), also when it starts with a digit (burst-digit-word, paste-digit-word).
- A digit above the number of rows and the letters `j`, `k`, `n`, `y` and `q` are text on an option (key-9, key-j, key-k, key-n, key-y, key-q).
- The text of several questions reaches the composer as one line each (three-escape-text). Cancel on the review does the same (three-review-cancel).
- A draft that was in the composer before the dialog keeps the keys. The dialog shows "Send or clear your message to answer · ctrl+s to stash". Enter queues the draft, and it goes out with the answer (draft-send-answer, draft-stash-answer, draft-clear-answer, draft-escape).
- Submit with nothing chosen sends "The user did not answer the questions." (three-partial-submit, multi-typed-erase).
- Alt+Enter and Ctrl+J add a line to the typed answer (one-typed-newline). Ctrl+G opens it in the editor (one-ctrl-g).
- The plan dialog's questions use the same form (`tests/fixtures/authorization/plan-mode-questions-120x40.json`).
- A question in print mode, which nobody can answer, stays as `tests/fixtures/authorization/ask-user-question-print.json` records.

## Scope

Owns: tools/question-dialog.
Touches shared: the composer's draft.
Out of scope: the idle timeout and its countdown (08) and the questions of a tool server (F11).

## Open questions

None.
