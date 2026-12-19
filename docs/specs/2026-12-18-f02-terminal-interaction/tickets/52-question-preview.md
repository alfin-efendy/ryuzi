---
id: f02-terminal-interaction/52
type: story
title: "The question dialog shows option previews and takes notes"
status: ready-for-agent
blocked_by: [38]
covers: [R65]
areas: [screen/question-dialog]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 52: The question dialog shows option previews and takes notes

## Outcome

Demo path: Focus the second layout, press `n`, type a note and accept. Compare the selected preview and note returned to the Model.

## Why

The schema accepts previews but the tool currently refuses them before the dialog opens. Spec: f02-terminal-interaction R65.

## Interfaces

Consumes (exists at this ticket's base):
- The active question, option focus and saved answers (from 38).
- The existing `preview` and `annotations` schema and the refusal in the question tool.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `question-preview-format-120x40.json` through the stock harness. Replay `tests/fixtures/authorization/ask-user-question-preview-notes-120x40.json` with `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT` unset, markdown, html and invalid. Include formatted options, switching focus, editing or cancelling a note, a revisit and a plain option. Keep rows, cursor, result, next tool schema, description length and facts. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Remove the preview-only refusal in `crates/ryuzi-engine/src/application/tools/question.rs`. Match focused previews and the `expected.flow` sequence Down, n, note, Enter, Enter. Verify: AS2 compares `expected.rows` and AC1 after each key.
- [ ] AC3 Use `RYUZI_QUESTION_PREVIEW_FORMAT` (ADR 0004) with the interactive fallback in chunk-sk23fbq3.js `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT`. Match the returned selection, preview and notes and the recorded annotations. Verify: compare AC1 and `expected.result` at the mock Provider. Compare schema keys, types and short functional text exactly. Use Ryuzi wording for longer descriptions and guidance and compare facts (ADRs 0025 and 0079).
- [ ] AC4 Update the proof and state of R65 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/question-dialog.
Touches shared: the dialog and the AskUserQuestion tool’s preview check.
Out of scope: F08 ticket 08 timeout and extended hosts. Its four existing recordings cover digit choice and review, Ctrl+G in Other, Other navigation and stopping by Esc or Chat about this. None covers the format matrix.

## Open questions

None.
