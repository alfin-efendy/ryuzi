---
id: f02-terminal-interaction/133
type: bug
title: "A line after a list item stays in the item"
status: ready-for-agent
blocked_by: []
covers: [R13, R40]
areas: [markdown/list-continuation]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 133: A line after a list item stays in the item

## Outcome

A line that directly follows a list item belongs to that item. Demo path: let the model reply with two list items and a line without an indent under them. The line stands under the text of the last item, as the recording shows it.

## Why

Models often write such lines. Ryuzi shows them as a paragraph of their own, so the list seems to end too early. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R13 and R40.

## Interfaces

Consumes:
- `tests/fixtures/terminal/screen-reader-background-entries-120x40.json`, the case `teammate` (existing).

Produces:
- No later ticket needs a new interface.

## Current behaviour

`list` in `markdown.rs` ends a list at the first line that is not indented. The recorded message of a teammate has such a line after its second item, and the reference draws it two cells in.

## Acceptance criteria

- [ ] AC1 Record `list-continuation-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the rows of each reply, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a list item and directly after it a line without an indent that starts no block of its own, then the line belongs to the item and is drawn as AC1 records it, in both renderers. Verify: a test of `markdown.rs` replays each reply. It fails at this ticket's base for the first case.
- [ ] AC3 Given the message of the teammate in the screen-reader mode, then its long line stands two cells in as recorded. Verify: replay rows 13 to 16 of the case `teammate`, step `detail`.
- [ ] AC4 Given a blank line after the item, or a line that starts a heading, a fence, a quote, a rule or a table, then the list ends or goes on as AC1 records it. Verify: replay these cases.
- [ ] AC5 A copy joins the wrapped rows of such a line without the indent. Verify: a test beside the existing ones for list items.
- [ ] AC6 This ticket changes no terminal test target. `terminal_reply_links`, `terminal_selection`, `terminal_screen_reader`, `terminal_default_renderer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R13 and R40 in the ledger name the new tests and lose this part of their gaps. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records one reply for each of these cases:

- Two items and a line without an indent, short and wider than the screen.
- The same under a numbered list and under a nested item.
- The same with a blank line between.
- An item followed directly by a heading, a fence, a quote, a rule and a table.

## Scope

Owns: markdown/list-continuation.
Changes most: `list` in `markdown.rs`.
Out of scope: a list inside a quote, and the numbering of lists.

## Hints (may be stale)

`list` starts at about line 684 of `markdown.rs`.

## Open questions

None.
