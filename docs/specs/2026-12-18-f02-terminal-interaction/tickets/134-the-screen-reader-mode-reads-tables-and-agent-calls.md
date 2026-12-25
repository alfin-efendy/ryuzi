---
id: f02-terminal-interaction/134
type: story
title: "The screen-reader mode reads tables and Agent calls as the reference does"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [screen-reader/tables-and-agents]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 134: The screen-reader mode reads tables and Agent calls as the reference does

## Outcome

With a screen reader a table is heard as sentences and an Agent call as a tool. Demo path: start `ryuzi --ax-screen-reader` and let the model reply with a table. Each row is one line that names each column before its value, without a box.

## Why

A table drawn with box characters is hard to follow by ear. An Agent call reads `Agent(Worker Alpha)`, where a Bash call starts with `tool:`. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes:
- `tests/fixtures/terminal/screen-reader-background-entries-120x40.json`, which holds the row `tool: Agent (Worker Alpha)` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `screen-reader-tables-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the lines of each case, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a table in a reply, then the mode reads it as AC1 records it. In the trace, `P4i` in `chunk-8ztk2q1k.js` writes one line for each row. Each value follows its header and a colon, and each part ends with a full stop unless it already ends a sentence. A table without rows gives its headers. Verify: a table test of the reader with each case.
- [ ] AC3 Given a table in a plan and in a teammate's message, then the mode reads it as AC1 records it. Verify: replay both.
- [ ] AC4 Given the launch of a teammate, then the mode reads `tool: Agent (Worker Alpha)` as recorded. A sub-agent's call reads as AC1 records it. Verify: replay the case `teammate` and the cases of AC1.
- [ ] AC5 The decorated renderers draw tables and Agent calls as before. Verify: their existing tests pass unchanged.
- [ ] AC6 This ticket changes the terminal test target `terminal_screen_reader`. `terminal_agents`, `terminal_teams` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R40 in the ledger names the new tests and loses this part of its gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository. The recordings start with `--ax-screen-reader`.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- A table with three columns, an empty cell, a cell that ends with a full stop, and bold text and code in cells.
- A row with fewer and one with more cells than the header.
- A table without rows, and a table with a row wider than the screen.
- The same table in a plan and in a teammate's message.
- A sub-agent's call while it runs, after it ended and after it failed.

## Scope

Owns: screen-reader/tables-and-agents.
Changes most: `entry_lines` in `reader.rs`.
Touches shared: `markdown.rs`, for a way to lay out a table as sentences.
Out of scope: the dialogs that ask yes or no (135).

## Hints (may be stale)

A reply is read through `markdown::marked_with` in `entry_lines`. `Entry::Agent` falls through to the rows without a glyph. The running call's name comes from `reader_call` in `conversation.rs`.

## Open questions

None.
