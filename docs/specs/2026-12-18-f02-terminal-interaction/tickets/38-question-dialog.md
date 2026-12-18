---
id: f02-terminal-interaction/38
type: story
title: "The question dialog pages through its questions"
status: draft
blocked_by: []
covers: [R65]
areas: [screen/question-dialog]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: The question dialog pages through its questions

## Outcome

The question dialog of the AskUserQuestion tool pages through its questions, takes single and multiple choices and free text, and ends with a review step. It also shows an option's preview and takes a note, in the format that `RYUZI_QUESTION_PREVIEW_FORMAT` names. Demo path: Run a tool call that asks two questions, one of them with options that carry a `preview`, and answer with a single choice, multiple choices, free text and a note.

## Why

R65 is partial: the preview-format variable is not read, and the dialog draws no option preview and takes no note, which the recording `tests/fixtures/authorization/ask-user-question-preview-notes-120x40.json` shows (`research/register.md` lists it as open). The AskUserQuestion tool is F08's, and its refusal of a call whose options carry a `preview` is the one thing that keeps these two from being built; who removes it is open. Spec: f02-terminal-interaction R65. F08 R20 says that "the preview format variable is f02/R65's".

## Interfaces

Consumes (exists at this ticket's base):
- The question dialog, compared by `apps/cli/tests/terminal_questions.rs` and `apps/cli/src/adapters/input/tui/tests/question_recordings.rs` (existing).
- The tool's input schema, which already has `preview` on an option and `annotations` with `preview` and `notes`, and its refusal `AskUserQuestion in this build takes options with no preview. Ask again in that form.` in `crates/ryuzi-engine/src/application/tools/question.rs` (existing, F08's file).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT` is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. The cases are: the variable unset, `markdown`, `html` and a value outside the two, each with a question whose options carry a `preview`. Each case records the dialog's rows after each key, the answer the tool returns, and the `AskUserQuestion` entry of the next request's tool list (its input keys and its description's length, not its words). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the call of `tests/fixtures/authorization/ask-user-question-preview-notes-120x40.json`, when its keys are sent, then the dialog's rows after every key and the answer returned equal the recording. Verify: a test at the AS2 seam compares that recording at 120x40.
- [ ] AC3 Given `RYUZI_QUESTION_PREVIEW_FORMAT` is unset, `markdown`, `html` or another value (ADR 0004 names the comparator's `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT` so; Ryuzi never reads the `CLAUDE_CODE_` name), then the dialog and the `AskUserQuestion` entry in the tool list equal AC1's recording for that value. The entry's input keys and types are compared as they are, and its description by the facts it carries, not its words (ADR 0025, ADR 0079). Verify: a test at the AS2 seam compares the rows and a test of the request compares the keys and the facts.
- [ ] AC4 The ledger row of R65 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit. The existing dialog tests stay green and are not edited.

## Scope

Owns: screen/question-dialog.
Touches shared: the AskUserQuestion tool's refusal of a `preview` (F08's file), if the owner's answer gives it to this ticket.
Out of scope: The AskUserQuestion tool (F08); `askUserQuestionTimeout` and the other question variables (F08 ticket 08).

## Hints (may be stale)

By static reading of `chunk-sk23fbq3.js`, the reference takes the variable's value only when it is `markdown` or `html`, and otherwise sets `markdown` for the interactive terminal client.

## Open questions

- Which ticket builds the option preview and the note in the dialog, and the removal of the tool's refusal of a `preview`? F08's ticket 08 covers the four dialog recordings and `askUserQuestionTimeout` but not previews. This ticket cannot build the variable's effect without them. It waits for the owner's answer given with this report.
