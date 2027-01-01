---
id: f02-terminal-interaction/185
type: story
title: "The screen-reader mode asks every question of two answers by letter"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [screen-reader/yes-or-no]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 185: The screen-reader mode asks every question of two answers by letter

## Outcome

With a screen reader every question of two answers asks `Enter y/n:` and takes a letter with Enter, the trust question and the bypass warning at the start included. Demo path: start `ryuzi --ax-screen-reader` in a new folder. The trust question reads `y.` and `n.` and waits for a letter and Enter.

## Why

Ryuzi has this form for the questions of `/permissions` and `/add-dir`, the switch of a Model and the fullscreen offer. The trust question, the bypass warning, the question about a found key, the plan mode question and the confirmations of `/plugin`, `/export`, `/effort` and `/usage` read as they are drawn. The source reads two answers with `U4i` (chunk-yvcsrpsf.js). The changelog of 2.1.353 says "Fixed NVDA skipping parts of yes/no questions in screen reader mode on Windows". The risk is high, because two of the questions trust a folder or bypass permissions. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The letter prompt of the mode (`yes_no.rs`, `reader.rs`, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, started with `--ax-screen-reader`, when each question of two answers that Ryuzi has is opened and answered with `y`, `yes`, `n`, `no`, another word, an empty Enter and Esc, then the lines and the bytes that each step writes are recorded. Verify: the new fixture tests/fixtures/terminal/screen-reader-yes-no-2.1.358-120x40.json exists, names the reference build and the questions it could not reach, and `make docs-check` accepts it.
- [ ] AC2 Given each of these questions, then it takes `y`, `yes`, `n` and `no` with Enter, and another answer asks again or cancels as recorded. Verify: a test at the terminal seam compares the lines.
- [ ] AC3 Given a letter and Enter that were written before the first line of the trust question or of the bypass warning, then they answer nothing: the folder stays untrusted and the mode stays off. Verify: a test for both questions reads the profile after the run.
- [ ] AC4 The order and grouping of the writes of a question equal the recording, since NVDA reads what is written at once. Verify: a test compares the writes. No run of NVDA is part of this ticket, and the ledger says so.
- [ ] AC5 The ledger row of R40 cites the fixture and tests, loses this part of its gap and names each question that AC1 could not reach. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. The lines are read from the terminal's output, as the existing tests of the mode do.

## Scope

Owns: screen-reader/yes-or-no.
Touches shared: `reader.rs`, and the dialogs of other families, whose answers do not change.
Out of scope: lists, tabs and questions with more answers (154), text fields (156), and VoiceOver (macOS).

## Open questions

None.
