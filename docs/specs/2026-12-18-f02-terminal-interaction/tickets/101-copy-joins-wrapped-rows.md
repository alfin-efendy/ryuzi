---
id: f02-terminal-interaction/101
type: story
title: "Copy every wrapped text without the line breaks of the screen"
status: ready-for-agent
blocked_by: [98]
covers: [R22]
areas: [screen/copy-soft-wraps]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 101: Copy every wrapped text without the line breaks of the screen

## Outcome

A prompt, a tool result, `!` output or a notice that wraps on the screen is copied as the line it was. Demo path: submit a prompt of more than 120 characters, select both of its rows and paste them elsewhere. The text has no line feed at the wrap.

## Why

`Above::wraps` holds the soft wraps of `markdown::layout` only, so every other wrapped text is copied with one line feed per wrap. Evidence: finding 6 of the second final review. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- A selection knows whether its anchor is inside the transcript's scroll box. (from 98)
- `Above::wraps` in `view.rs`, `Highlight::text` in `selection.rs`, and the row breakers in `wrap.rs` (existing).
- The steps `reply-soft` and `reply-cross` (`spans0`, `spans1`) and `wrap-soft` and `wrap-hard` (`finaldraft0`, `finaldraft1`) of `tests/fixtures/terminal/screen-selection-120x40.json` (existing).

Produces (exact, because 102 builds on it):
- For each transcript row, whether it continues the row above it in the same text, and how many spaces the wrap left out between them.

## Acceptance criteria

- [ ] AC1 Record `copy-soft-wraps-120x40.json` in `tests/fixtures/terminal/` first in fullscreen. Use the cases listed under Edge cases to pin. For each, make one selection over the wrap alone and one that also crosses a real line end. Verify: the fixture gives the drawn rows, the inverse cells and the text of each clipboard write, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given each case of AC1, then the copied text equals the recorded write, and a wrap adds nothing or the spaces it left out. A real line end stays a line feed. The trace: `iS` in `chunk-jejvrp4j.js` marks a wrapped row as a continuation, with or without an elided separator. `Ih`, `Fh` and `wx` join such rows and trim spaces only at a real line end. Verify: replay AC1 in `terminal_selection` and compare every write.
- [ ] AC3 List items, quotations and tables follow AC1. The second final review could not judge from the source whether they join. Verify: name for each of the three what the recording shows, in the fixture's `coverage` and in R22.
- [ ] AC4 The cells that a selection never takes stay out of the copied text: the gutter of an entry, the indent of a result and the line numbers where AC1 leaves them out. The drawn cells do not change. Verify: the existing replays of `terminal_selection` and the frame tests pass unchanged. An adapter test copies a joined text whose middle row has scrolled out of view.
- [ ] AC5 This ticket changes the terminal test target `terminal_selection`. `terminal_tool_rows`, `terminal_composer`, `terminal_shell` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R22 in the ledger names the new tests and loses this part of its gap. A kind of row that AC1 could not record stays named. The ticket cell names the next open ticket of the row. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness, raw SGR reports and `tools/clipboard-stand-in` (ADRs 0001 and 0083). Unit tests cover the wrap information of each row breaker. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recorded writes, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- A submitted prompt with a wrapped first line and a second line.
- A `!` command, and a line of its output.
- A Bash result and a Read result opened by a click.
- A call row wider than the screen.
- A Write result with a wrapped line.
- A tool error.
- A command's result, and a notice.
- A list item, a quotation, a table cell and a code line of a reply.
- A word longer than the row.

## Scope

Owns: screen/copy-soft-wraps.
Changes most: `Frame::above_with` in `view.rs`.
Touches shared: `wrap.rs`, `Entry::transcript_rows` and `result_rows` in `view.rs`, `Highlight::text` and `Frame::selected_text`.
Out of scope: how a row wraps, the draft's own rows, panels, `/copy` and the export.

## Hints (may be stale)

`wraps` is a sorted list of a row and its spaces. `wrap::hard`, `wrap::words` and `wrap::graphemes` return the rows without saying which of them continue a line.

## Open questions

None.
