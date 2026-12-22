---
id: f02-terminal-interaction/98
type: story
title: "Keep a selection below the transcript in place while the transcript scrolls"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [screen/selection-coordinates]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 98: Keep a selection below the transcript in place while the transcript scrolls

## Outcome

Text selected in the draft, the footer or a panel stays selected while a reply streams above it. Demo path: with `copyOnSelect` false, select a word of the draft while a long reply streams at the bottom of the transcript. The highlight stays on that word, and Ctrl+C copies it.

## Why

Ryuzi stores a selection on a fixed row as `skipped + mouse.row`. When the followed view scrolls, `skipped` grows and the highlight climbs into the transcript. A drag in progress moves its anchor and copies the wrong rows, and so does a later Ctrl+C. Evidence: finding 2 of the second final review. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- `Selection`, `Cell` and `Highlight` in `selection.rs`, `Shell::mouse`, `Frame::draw_selection` and `Frame::selected_text` (existing).
- The held replies of `tests/fixtures/terminal/transcript-keys-120x40.json` (`stream`) and the controls `finaldraft0`, `finaldraft1`, `spans0` and `spans1` of `tests/fixtures/terminal/screen-selection-120x40.json` (existing).

Produces (exact, because 101 and 105 build on it):
- A selection knows whether its anchor is inside the transcript's scroll box. With an anchor outside it, both ends are screen cells. With an anchor inside it, both ends follow the transcript as AC2 says.

## Acceptance criteria

- [ ] AC1 Record `fixed-selection-scroll-120x40.json` in `tests/fixtures/terminal/` first in fullscreen, with a reply long enough that the view follows it and with ticks released between the snapshots. Repeat each case with `copyOnSelect` true and `false`, where Ctrl+C follows. Use the cases listed under Edge cases to pin. Verify: the fixture gives, per snapshot, the inverse cells, the transcript's first and last row, the clipboard writes of `tools/clipboard-stand-in`, build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a selection whose anchor is outside the scroll box, when the transcript scrolls by a reply or by the wheel, then the inverse cells stay at the same rows and columns. Given an anchor inside the scroll box, then follow AC1. The trace is `followScroll` in `chunk-jejvrp4j.js`. While the button is held, the anchor moves with the text and the other end stays under the pointer (`Sx`). After the release both ends move when both are inside the box (`vx`). Nothing moves when only the anchor is inside. Verify: replay AC1 in `terminal_selection` and compare every inverse cell.
- [ ] AC3 Given each case of AC1, then the text copied on release and by a later Ctrl+C equals the recorded write. Text of a transcript selection that has scrolled out of view is still copied (`zh` and `wx` in `chunk-jejvrp4j.js`). Verify: compare the stand-in's writes, and add an adapter test in `apps/cli/src/adapters/input/tui/tests/pointer.rs` that grows the transcript between the press, the motion and the release.
- [ ] AC4 The word and row anchors of a double and a triple click keep their unit under AC2 (`anchorSpan` in `Sx`). A Shift with an arrow key extends a fixed selection from where it is drawn. Verify: adapter tests with a transcript that grows after a double click in the draft and before Shift+Right.
- [ ] AC5 This ticket changes the terminal test target `terminal_selection`. `terminal_tool_rows`, `terminal_scrolling`, `terminal_questions` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R22 in the ledger names the new tests and loses this part of its gap. The parts of 101, 102, 105, 106, 107 and 108 stay, and the ticket cell names the next open one. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness, raw SGR reports and the loopback mock Provider (ADRs 0001 and 0083). Release the ticks through the mock's `/__mock/tick` route. Wait for the inverse cell or the new row before a snapshot. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- A finished drag in the draft, and one in the footer.
- A drag in the draft that is held across a tick, then moved and released.
- A drag from the draft up into the transcript, finished and held.
- A drag from the transcript down into the draft, finished and held.
- A drag inside the transcript, finished and held.
- A wheel notch after a finished drag in the draft.
- `/help` open over a streaming reply with a selection in its body, if the reference lets the reply scroll under it.

## Scope

Owns: screen/selection-coordinates.
Changes most: `Shell::mouse` in `shell.rs`.
Touches shared: `Selection` and `Highlight` in `selection.rs`, `Frame::draw_selection`, `Frame::selected_text` and `Frame::word_row` in `view.rs`.
Out of scope: joining wrapped rows on copy (101), a URL under a double click (102), other mouse buttons (105) and clicks on dialog options (107).

## Hints (may be stale)

`Selection::fixed` says only that one end reached a fixed row. `Highlight::runs` takes the transcript's rows up to `bottom`, and `Frame::fixed_rows` reads the rows below them.

## Open questions

None.
