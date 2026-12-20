---
id: f02-terminal-interaction/38
type: story
title: "The question dialog pages through its questions"
status: ready-for-agent
blocked_by: []
covers: [R65]
areas: [screen/question-dialog]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: The question dialog pages through its questions

## Outcome

Demo path: Answer a single choice, toggle several choices, type free text, return from review to edit an answer and submit.

## Why

The current tests cover forward paging. A return visit can change the answers sent from review. Spec: f02-terminal-interaction R65.

## Interfaces

Consumes (exists at this ticket's base):
- The dialog, page-change input guard, review screen and AskUserQuestion answers (existing).

Produces:
- The active question, option focus and saved answers survive page changes as recorded.

## Acceptance criteria

- [ ] AC1 Record `question-paging-120x40.json` through the stock harness. Extend `tests/fixtures/authorization/ask-user-question-three-questions-120x40.json` with a separate run. Move with Left, Right, Tab and Shift+Tab across answered and skipped pages. Edit a single choice, untoggle a multi-select item, enter free text, return from review twice and submit or cancel. Keep focus, markers, cursor and next request. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match focus, preserved choices, free text and review rows on each return. Preserve the page-change input guard. Verify: AS2 compares AC1 with the existing fixture’s `expected.flow` and `expected.rows` for shared steps and the new frames for revisits.
- [ ] AC3 The submitted result contains the final recorded answers and omissions. Cancellation sends only what the recording shows. Verify: compare the mock Provider results, including joined labels and the unanswered page, against AC1 and `expected.result`.
- [ ] AC4 Update the proof and state of R65 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`. Keep the existing digits, edit-ctrlg, other-navigation and stopped tests as guards.

## Scope

Owns: screen/question-dialog.
Touches shared: the shell frame and its input adapter.
Out of scope: preview, notes and the preview refusal (52), timeout and extended questions (F08 ticket 08).

## Open questions

None.
