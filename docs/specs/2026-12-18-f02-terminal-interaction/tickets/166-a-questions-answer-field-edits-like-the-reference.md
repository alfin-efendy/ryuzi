---
id: f02-terminal-interaction/166
type: story
title: "The answer field of a question takes lines and editing keys"
status: ready-for-agent
blocked_by: []
covers: [R58, R65]
areas: [dialogs/question-field]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 166: The answer field of a question takes lines and editing keys

## Outcome

Text of several lines pasted into a question's answer stays readable, the cursor moves inside the field, and Up on the first option goes to the field. Demo path: open a question, paste three lines into `Type something`, press Left twice and type a letter.

## Why

The changelog of 2.1.349 says "Fixed several lines pasted into an answer to Claude's question showing as one line with `�` between them". Ryuzi takes the line breaks out and joins the lines without a space (`paste` in `apps/cli/src/adapters/input/tui/question.rs`), so the Model gets another text than the user pasted. `tests/fixtures/terminal/question-bindings-120x40.json` records two more differences that the ledger names: Up and Ctrl+P on option 1 of a one-question dialog go to the answer field (`def-up`), and the field has its own Left, Right, Ctrl+E and Ctrl+K. Spec: f02-terminal-interaction R58, R65.

## Interfaces

Consumes (exists at this ticket's base):
- The question dialog (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when three lines with CR LF and with LF, a text of 1,200 characters and a tab are pasted into the answer field of a one-choice and a several-choice question and into the notes of a preview, then edited with Left, Right, Home, End, Ctrl+E, Ctrl+K, Ctrl+W and Backspace and sent, then the rows, the cursor and the answer that the Model gets are recorded. Verify: the new fixture tests/fixtures/terminal/question-field-editing-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each paste, then the rows and the answer equal the recording, and no line break is lost in silence. Verify: a test at the terminal seam compares the fixture and the tool result.
- [ ] AC3 Given each editing key, then the cursor and the text equal the recording. Verify: the same test, and the step of `question-bindings-120x40.json` that uses them.
- [ ] AC4 Given Up or Ctrl+P on the first option of a one-question dialog, then the focus goes to the answer field. With several questions it stays as recorded. Verify: a test compares `def-up`, and `tests/fixtures/terminal/question-paging-120x40.json` still holds.
- [ ] AC5 In screen-reader mode an empty Enter in the field says `Enter some text, or Escape for the list.`, and the number line of a several-choice question takes full-width and ideographic commas and the ideographic space (chunk-yvcsrpsf.js). Verify: a test at the adapter seam.
- [ ] AC6 The ledger rows of R58 and R65 cite the fixture and tests and lose these parts of their gaps. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: dialogs/question-field.
Touches shared: none.
Out of scope: a picture in the field (145) and a question that waits for the draft (F08).

## Open questions

None.
