---
id: f02-terminal-interaction/154
type: story
title: "The screen-reader mode answers every list by number"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [screen-reader/lists-and-forms]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 154: The screen-reader mode answers every list by number

## Outcome

With a screen reader every list is read with numbers and takes one with Enter, and tabs say which one is selected. Demo path: start `ryuzi --ax-screen-reader`, open `/theme`, type `2` and press Enter. The second theme is chosen.

## Why

Ryuzi has this form for questions, permission and plan prompts, the exit dialog and a few confirmations. Every other list takes the keys of the decorated list. The source reads lists with `L$e` (chunk-yvcsrpsf.js). Two entries of the changelog change the mode: 2.1.345 "MCP questions and forms, tabs and `/diff` now say what's selected", and 2.1.347 "prompts in background sessions took only Esc". The questions of two answers are 185. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The number prompt of the mode (`reader.rs`, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, started with `--ax-screen-reader`, when each list, tab strip and question of more than two answers that Ryuzi has is opened, the review page of several questions among them, answered with a number, a refused number, a letter, an empty Enter and Esc, and when `/diff` and the tabs of `/permissions` are walked, then the lines and the bytes that each step writes are recorded. Verify: the new fixture tests/fixtures/terminal/screen-reader-lists-2.1.358-120x40.json exists, names the reference build and the dialogs it could not reach, and `make docs-check` accepts it.
- [ ] AC2 Given each list, then Ryuzi reads and answers it as recorded, and a digit chooses nothing before Enter. Verify: a test at the terminal seam compares the lines.
- [ ] AC3 Given tabs and `/diff`, then the mode says what is selected as recorded. Verify: the same test.
- [ ] AC4 Given a prompt in an attached background Session, then it is read and answered like one of the main Session. Verify: a test with a background Session.
- [ ] AC5 The ledger row of R40 cites the fixture and tests, loses these parts of its gap and names each dialog that AC1 could not reach. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. The lines are read from the terminal's output, as the existing tests of the mode do.

## Scope

Owns: screen-reader/lists-and-forms.
Touches shared: `reader.rs`, and the dialogs of other families, whose answers do not change.
Out of scope: questions of two answers (185), what a reply reads like (155), text fields (156), and VoiceOver (macOS).

## Open questions

None.
