---
id: f02-terminal-interaction/147
type: story
title: "A copy holds the selected text, once and in order"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [selection/copied-text]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 147: A copy holds the selected text, once and in order

## Outcome

What the mouse selects in fullscreen is what the clipboard gets, also when the transcript scrolls or a list covers it. Demo path: press in a long reply, drag past the lower edge until it has scrolled ten rows, release, and paste. Every row is there once.

## Why

Four entries of the changelog name faults of selecting: 2.1.345 "copied text being repeated or out of order when you scroll while selecting", 2.1.346 "missing or repeating lines ... when you scroll or drag past the edge while selecting, or make the window shorter", 2.1.347 "extra lines from behind the `@` and `/` menus, or missing words under the \"Jump to bottom\" label", 2.1.341 "sometimes not copying the text you selected, and not following new output after you scroll to the bottom". Ryuzi has recordings for some of these, and the ledger names three differences: a drag past the edge does not scroll, the backticks of a submitted prompt stay, and the line numbers of a diff are copied. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- The selection and its joined rows (`apps/cli/src/adapters/input/tui/selection.rs`), and the stand-in clipboard of the tests (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen, when a drag goes past the upper and the lower edge and is held, when the wheel turns during a drag in both directions, when new output arrives during a drag, when the window gets 10 rows shorter with a selection, when a drag crosses an open command list, an open @ list and the jump label, and when a submitted prompt with backticks, an Edit diff and a written file are selected whole, then the screen and the copied text after each release are recorded. Verify: the new fixture tests/fixtures/terminal/selection-copies-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a drag held past an edge, then the transcript scrolls as recorded and the copy holds every row between the press and the release once. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the wheel, new output or a shorter window during a selection, then the copy holds the selected text in order, without a row missing or twice. Verify: the same test, and a test at the adapter seam that checks the property for 200 random sequences of wheel, output and resize with a fixed seed.
- [ ] AC4 Given a list or the jump label over the selected rows, then the copy holds the recorded text and no row from behind it. Verify: the same test.
- [ ] AC5 Given a submitted prompt, then the copy and the cells leave the backticks out as recorded. Given a diff and a written file, then the copy leaves out the gutter as recorded. Verify: the same test.
- [ ] AC6 Given the view scrolled up and then down to the end with the wheel, then it follows new output again. Verify: a test at the terminal seam.
- [ ] AC7 The ledger row of R22 cites the fixture and tests and loses these parts of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: selection/copied-text.
Touches shared: none.
Out of scope: selecting with keys (148), the clipboard's transport (f13-host-handoff/02), and the classic renderer, where the terminal selects.

## Open questions

None.
