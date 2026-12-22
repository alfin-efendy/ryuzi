---
id: f02-terminal-interaction/102
type: story
title: "Select a whole URL with a double click"
status: ready-for-agent
blocked_by: [101]
covers: [R22]
areas: [screen/url-under-pointer]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 102: Select a whole URL with a double click

## Outcome

A double click on any part of a URL selects the URL without the punctuation around it. Demo path: double-click the host name in a reply that says `See https://example.invalid/a?b=c, then stop.` The selection is `https://example.invalid/a?b=c`.

## Why

A double click selects one run of characters of one class, so it stops at `:` and `?`. Evidence: finding 6 of the second final review. `mouse-selection-120x40.json` names the reference's rule as source only. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- For each transcript row, whether it continues the row above it in the same text, and how many spaces the wrap left out between them. (from 101)
- `word` and `Selection::span` in `selection.rs`, `Frame::word_row` in `view.rs`, and `reply_links::at` with `markdown::trim_url` (existing).

Produces (exact, because 106 builds on it):
- One lookup that takes a screen cell and gives the URL under it with its first and last column in that row, or nothing. It reads `http`, `https` and `file` URLs, also one that continues on the rows above or below.

## Acceptance criteria

- [ ] AC1 Record `double-click-url-120x40.json` in `tests/fixtures/terminal/` first in fullscreen. Use the cases listed under Edge cases to pin. Verify: the fixture gives the inverse cells and the clipboard write per case, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given each case of AC1, then the inverse cells and the write equal the recorded ones. The trace is `yx` in `chunk-jejvrp4j.js`, which `fx` calls before the word rule. It reads the printable ASCII around the cell except `<`, `>`, `"`, `'`, the backtick and the space. It takes the last `http://`, `https://` or `file://` at or before the cell. It drops trailing `.,;:!?` and closing brackets without a partner. A URL that wraps selects only its part in the clicked row. A text cut with `…` is no URL. Verify: replay AC1 in `terminal_selection`, and unit-test the lookup for each rule.
- [ ] AC3 A double click elsewhere selects the run it selects today, and a drag after a double click on a URL extends by whole words and keeps the URL (`gx`). Verify: `mouse_selection_clicks_and_clearing` and the double-click steps of `screen-selection-120x40.json` pass unchanged. Replay the drag of AC1.
- [ ] AC4 This ticket changes the terminal test target `terminal_selection`. `terminal_tool_rows`, `terminal_reply_links` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC5 R22 in the ledger names the new tests and loses this part of its gap. The ticket cell names the next open ticket of the row. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness, raw SGR reports and `tools/clipboard-stand-in` (ADRs 0001 and 0083), and unit tests of the lookup. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- The scheme, the host, the path and the query of a URL in a reply.
- The comma after that URL, and the word before it.
- A URL in brackets, one with balanced brackets inside it, and one in quotation marks.
- Two URLs joined without a space.
- A `file:///` URL.
- A URL that wraps over two rows, on each row.
- A URL in a submitted prompt, in an opened tool result and in the draft.
- A URL cut with `…`.
- A drag after the double click, across the next word.

## Scope

Owns: screen/url-under-pointer.
Changes most: `Selection::span` in `selection.rs`.
Touches shared: `Frame::word_row` in `view.rs` and `reply_links::at` in `reply_links.rs`, which takes the new lookup for its visible text.
Out of scope: opening a URL (106), the look of a link, and the hover of a link.

## Open questions

None.
