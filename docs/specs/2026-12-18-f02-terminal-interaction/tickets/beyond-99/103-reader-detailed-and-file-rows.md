---
id: f02-terminal-interaction/103
type: story
title: "Read detailed rows, file results and older shell output in screen-reader mode"
status: ready-for-agent
blocked_by: []
covers: [R40, R21]
areas: [screen/reader-detailed-rows]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 103: Read detailed rows, file results and older shell output in screen-reader mode

## Outcome

In screen-reader mode Ctrl+O reads what a collapsed row left out, and a file result says that it is a tool or a tool error. Demo path: start with `--ax-screen-reader`, let the Model read two files and write 60 lines, and press Ctrl+O. The reads and the whole content are read out.

## Why

`reader.rs` never reads `Frame::detailed`, so Ctrl+O reveals nothing although rows end with `(ctrl+o to expand)`. `FileChange`, `FileError` and `Shell` fall into the catch-all of `entry_lines`: Write and Edit lose `tool:`, failures lose `tool error:`, and older `!` output does not fold. `Summary` and `ToolError` are always read. Evidence: finding 5 of the second final review and polish 3 of the standards review. Spec: f02-terminal-interaction R40, R21.

## Interfaces

Consumes (exists at this ticket's base):
- `entry_lines`, `call_lines` and `label` in `reader.rs`, `Frame::detailed`, `Entry::transcript_rows` and `results::shell_preview` (existing).
- The controls `tests/fixtures/terminal/screen-reader-120x40.json` (launch `flag`) and `tests/fixtures/terminal/screen-reader-questions-and-groups-120x40.json` (launches `reads`, `bash`, `output`), and the calls of `tests/fixtures/terminal/result-kinds-120x40.json` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `screen-reader-details-120x40.json` in `tests/fixtures/terminal/` first under `--ax-screen-reader`, with a snapshot before Ctrl+O, after it and after a second Ctrl+O. Use the cases listed under Edge cases to pin. Verify: the fixture gives the flat rows, the native cursor, the order of the output, build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given Ctrl+O, then the detailed rows are read as in AC1, and a second Ctrl+O returns to the short rows. A row that says `(ctrl+o to expand)` has something to reveal. Verify: replay AC1 in `terminal_screen_reader`, and test `reader::lines` with `Frame::detailed` on and off.
- [ ] AC3 Given a Write, an Edit and a failed Edit, then they are read with the labels and the rows of AC1. The trace: `chunk-d6s07s7y.js` draws a call's first cell with `Ipe`, whose label is `tool error:` for an error and `tool:` otherwise (`chunk-cmp2kfjv.js`). Verify: replay AC1, and compare `reader::entry_lines` for each entry.
- [ ] AC4 Given a second `!` command, then the output of the first folds as in AC1, and the output of the last is read whole. Verify: replay the `!` case of AC1.
- [ ] AC5 A compaction summary and a tool validation error are read only where AC1 reads them. Verify: replay both cases of AC1 before and after Ctrl+O.
- [ ] AC6 `messages` in `wheel.rs` counts a `FileError` as two messages, its call and its result, like every other tool call. The reference compares the length of its message list with 20 (`kt` and `st` in `chunk-8zjhzam1.js`), and a failed call has both messages there. R21's gap names the row of a monitor event (`Entry::Cut`), which no recording counts. Verify: a unit test of `messages` with a failed Edit, and `wheel/tests.rs` unchanged otherwise.
- [ ] AC7 This ticket changes the terminal test target `terminal_screen_reader`. `terminal_tool_rows`, `terminal_theme` (the `mermaid_reader_*` cases), `terminal_scrolling`, `terminal_shell` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC8 R40 and R21 in the ledger name the new tests, lose the parts this ticket closes and keep the rest. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness and the loopback mock Provider (ADRs 0001 and 0083), and adapter tests of `reader.rs`. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's rows, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- Two reads and a search in one group.
- A Write of 3 lines, and one of 60 lines.
- An Edit, and an Edit over the limit.
- A failed Edit with a long error.
- `!seq 1 20` followed by `!echo tail`.
- `/compact` with its summary.
- A call that fails its input check.

## Scope

Owns: screen/reader-detailed-rows.
Changes most: `entry_lines` in `reader.rs`.
Touches shared: `reader::lines`, `messages` in `wheel.rs`, and the reader branch of `Shell::draw_with` in `shell.rs`.
Out of scope: questions and permission prompts, the announcement delays, a Session that was reopened (99), and other tools without a recorded row.

## Hints (may be stale)

`Frame::above_with` skips `Summary` and `ToolError` when `detailed` is off. `reader::lines` does not. `call_lines` already writes both labels for Bash.

## Open questions

None.
