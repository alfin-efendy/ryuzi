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

The Model's question has no previews and no "Chat about this" row. Typing on any option answers in the user's own words, Escape moves the typed text to the composer, and the other calls of the same reply do not run. Demo path: ask a question in the shell, type on the second option, press Enter, and read the answer in the next request.

## Why

Ryuzi's dialog has the form of 2.1.337: the preview layout (`apps/cli/src/adapters/input/tui/question.rs`), the row "Chat about this", and the remaining calls of the reply run after the answer. Spec: f08-actions-and-tools R20.

- 2.1.339: "Removed option previews and the "Chat about this" row from Claude's questions in the terminal". The row's words have no hit in the strings of 2.1.358. The input key `preview` is still in the tool's published types.
- 2.1.339: type on any option to answer in your own words, and Escape moves what you typed to the prompt.
- 2.1.345: other actions that the Model had planned in the same reply no longer run after a question, and the Model decides again with the answer.

[ADR 0041](../../../adr/0041-ask-and-approve-plans-without-the-hosted-check-or-auto-mode.md) keeps the question tool as the reference has it.

## Interfaces

Consumes (exists at this ticket's base):
- The question dialog, its review step and its answers in the next request (existing).
- The composer's draft (existing).
Produces (exact, because 08 builds on it):
- `the question dialog of 2.1.358, without previews and without the chat row`

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/ask-user-question-typed-answer-120x40.json: one question, one with several choices, and three questions with their review. In each, a choice by its digit, by Enter and by typing on the first and on a later option; Escape with and without typed text; an input whose options carry `preview`; and a reply that holds a question, a Write and a read-only Bash call. Each case records the grid, the keys, the composer's draft, the next request and the journal. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each question of AC1, then the grid equals the recording, with no preview pane and no "Chat about this" row, also when the input carries `preview`. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given text typed on an option and Enter, then the next request carries the text as the recording carries it. Verify: a test at the shell seam compares the request.
- [ ] AC4 Given typed text and Escape, then the question ends as recorded, and the text stands in the composer. Given Escape without text, then it ends as recorded. Verify: a test at the shell seam compares the grid and the request.
- [ ] AC5 Given a reply with a question and other calls, when the question is answered, then the other calls do not run, their results are the recorded ones, and the next request goes out with the answer. Verify: a test at the shell seam reads the files and the request.
- [ ] AC6 The fixtures `tests/fixtures/authorization/ask-user-question-preview-notes-120x40.json`, `tests/fixtures/authorization/ask-user-question-digits-120x40.json`, `tests/fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json`, `tests/fixtures/authorization/ask-user-question-other-navigation-120x40.json` and `tests/fixtures/authorization/ask-user-question-stopped-120x40.json` record the older form. Each test that replays one either replays the new fixture, or keeps the steps that 2.1.358 did not change and names them. Verify: the pull request lists each such test and what it replays.
- [ ] AC7 The ledger row of R20 has the state `partial` with the new tests as proof and a gap that names only what 08 still builds. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the requests and the Session journal out, against the mock Provider.

## Edge cases to pin

- A word typed quickly, or pasted, on an option is text and not a key (33).
- The plan dialog's questions use the same form (`tests/fixtures/authorization/plan-mode-questions-120x40.json`).
- A question in print mode, which nobody can answer, stays as `tests/fixtures/authorization/ask-user-question-print.json` records.

## Scope

Owns: tools/question-dialog.
Touches shared: the composer's draft.
Out of scope: the idle timeout and its countdown (08), the variable for the preview's format (f02-terminal-interaction R65) and the questions of a tool server (F11).

## Open questions

None.
