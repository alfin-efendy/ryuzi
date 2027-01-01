---
id: f02-terminal-interaction/154
type: story
title: "The screen-reader mode answers every list by number and every yes-or-no question by letter"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [screen-reader/lists-and-forms]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 154: The screen-reader mode answers every list by number and every yes-or-no question by letter

## Outcome

With a screen reader every list is read with numbers and takes one with Enter, and every question of two answers asks `Enter y/n:`. Demo path: start `ryuzi --ax-screen-reader` in a new folder. The trust question reads `y.` and `n.` and waits for a letter and Enter.

## Why

Ryuzi has this form for questions, permission and plan prompts, the exit dialog and a few confirmations. Every other list takes the keys of the decorated list, and the trust question at the start, the bypass warning, the question about a found key, the plan mode question and the confirmations of `/plugin`, `/export`, `/effort` and `/usage` read as they are drawn. The source reads lists with `L$e` and two answers with `U4i` (chunk-yvcsrpsf.js). Three entries of the changelog change the mode: 2.1.345 "MCP questions and forms, tabs and `/diff` now say what's selected", 2.1.347 "prompts in background sessions took only Esc", 2.1.353 "Fixed NVDA skipping parts of yes/no questions in screen reader mode on Windows". The risk is high because two of the questions trust a folder or bypass permissions. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The number prompt and the letter prompt of the mode (`yes_no.rs`, `reader.rs`, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, started with `--ax-screen-reader`, when each list, tab strip and question that Ryuzi has is opened, the review page of several questions among them, answered with a number, a refused number, a letter, an empty Enter and Esc, and when `/diff` and the tabs of `/permissions` are walked, then the lines and the bytes that each step writes are recorded. Verify: the new fixture tests/fixtures/terminal/screen-reader-lists-2.1.358-120x40.json exists, names the reference build and the dialogs it could not reach, and `make docs-check` accepts it.
- [ ] AC2 Given each list, then Ryuzi reads and answers it as recorded, and a digit chooses nothing before Enter. Verify: a test at the terminal seam compares the lines.
- [ ] AC3 Given each question of two answers, then it takes `y`, `yes`, `n` and `no` with Enter, and no key that was read before its first line answers it. Verify: the same test, and one that writes `y` and Enter before the trust question is drawn: the folder stays untrusted.
- [ ] AC4 Given tabs and `/diff`, then the mode says what is selected as recorded. Verify: the same test.
- [ ] AC5 Given a prompt in an attached background Session, then it is read and answered like one of the main Session. Verify: a test with a background Session.
- [ ] AC6 The order and grouping of the writes of a yes-or-no question equal the recording, since NVDA reads what is written at once. Verify: a test compares the writes. No run of NVDA is part of this ticket, and the ledger says so.
- [ ] AC7 The ledger row of R40 cites the fixture and tests, loses these parts of its gap and names each dialog that AC1 could not reach. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. The lines are read from the terminal's output, as the existing tests of the mode do.

## Scope

Owns: screen-reader/lists-and-forms.
Touches shared: `reader.rs`, and the dialogs of other families, whose answers do not change.
Out of scope: what a reply reads like (155), text fields (156), and VoiceOver (macOS).

## Open questions

None.
