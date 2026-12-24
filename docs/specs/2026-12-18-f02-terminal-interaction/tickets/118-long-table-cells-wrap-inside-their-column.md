---
id: f02-terminal-interaction/118
type: story
title: "Long table cells wrap inside their column"
status: ready-for-agent
blocked_by: []
covers: [R13, R22]
areas: [reply/table-wraps]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 118: Long table cells wrap inside their column

## Outcome

A reply's table fits the terminal: a long cell wraps inside its column and the borders stay whole. Demo path: at 120 columns, let a reply hold a table with one cell of 200 characters. The cell takes several rows between its borders.

## Why

`table` in `markdown.rs` gives each column its natural width, so a long cell pushes the table past the edge of the screen. The reference wraps the cell, and its source turns a table that still does not fit into a list of `header: value` lines. Evidence: answer 8 of the spec verdict in the third final review. Spec: f02-terminal-interaction R13 and R22.

## Interfaces

Consumes:
- `table` in `markdown.rs`, and laid rows that mark a wrap for the copy (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `table-cell-wraps-120x40.json` in `tests/fixtures/terminal/` first, with the tables listed under Edge cases to pin. Verify: the fixture gives the rows and styles of each table, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a table wider than the terminal, then its columns get the widths and its cells break at the places AC1 shows. In the trace (`Cr` in `chunk-jqy333nh.js`), natural widths are used if they fit. Otherwise each column gets the width of its longest word and a share of the rest, and a word is broken only if the words do not fit. A column is at least 3 cells wide, and 4 cells stay free at the edge. Verify: adapter tests replay each table with its cells.
- [ ] AC3 Given a row whose cells take different numbers of lines, then the shorter cells stand in the middle, as AC1 shows. Verify: replay that table.
- [ ] AC4 Given a cell that would take more than 4 lines, or a table that does not fit, then the table becomes a list of `header: value` lines with a rule between the rows. The trace is `eo` in the same file, whose rule has at most 40 `─`. Verify: replay both tables of AC1.
- [ ] AC5 Given a table of more than 200 rows, then the line that AC1 shows replaces the rows after the limit (`… N more rows not shown` in the trace). Verify: replay that table.
- [ ] AC6 A copy over a wrapped cell gives the recorded text. Verify: replay the steps `cell-wrap`, `cell-only` and `table-cross` of the case `table` in `copy-soft-wraps-120x40.json`, with their cells.
- [ ] AC7 A table that fits draws as before, and so do a table in a quote and the tables of `reply-rendering-*`. Verify: their existing tests pass unchanged.
- [ ] AC8 This ticket changes the terminal test target `terminal_selection`, where the case `table` is replayed. `terminal_theme`, `terminal_reply_links`, `terminal_sessions`, `terminal_default_renderer`, `terminal_screen_reader` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC9 R13 and R22 in the ledger name the new tests, and R22 loses the drawing difference about table cells. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these tables:

- Two columns with one long cell, and five columns with a long cell in each of two.
- A cell with one word longer than its column.
- A cell that needs 4 lines, and one that needs 5.
- So many columns that the table cannot fit.
- A table of 201 rows.
- A long cell with wide characters, one with bold text and inline code, and one with a URL.
- A right-aligned and a centred column with a long cell.
- The first table in the classic renderer.

## Scope

Owns: reply/table-wraps.
Changes most: `table` in `markdown.rs`.
Touches shared: none expected.
Out of scope: a table inside a quote (`quoted_table`), and how screen-reader mode reads a table.

## Open questions

None.
