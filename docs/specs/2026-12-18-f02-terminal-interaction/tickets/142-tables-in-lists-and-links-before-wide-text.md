---
id: f02-terminal-interaction/142
type: story
title: "A table inside a list is a table, and a link ends before wide text"
status: ready-for-agent
blocked_by: []
covers: [R13]
areas: [reply/blocks-in-lists]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 142: A table inside a list is a table, and a link ends before wide text

## Outcome

A reply keeps the form of a table under a list item, of a heading used as an item and of a link that Chinese, Japanese or Korean text follows, and a changed `maxProseWidth` applies at once. Demo path: let a reply hold a list whose second item has a table. The table has its borders.

## Why

Two entries of the changelog name faults that Ryuzi copied from 2.1.337 or may have, and the ledger names two more. Spec: f02-terminal-interaction R13.

- 2.1.341: "Fixed missing items in very long lists, tables inside lists showing as plain text, and Hindi, Bengali and similar text being cut at the right edge". Ryuzi draws such a table with bars and dashes, as `tests/fixtures/terminal/list-continuation-120x40.json` records 2.1.337. The cut text is 173's.
- 2.1.353: "Fixed links such as `http://localhost:3000` breaking when Chinese, Japanese or Korean text follows the port".
- The ledger: an item whose text is a heading keeps its `#` in Ryuzi, and a changed `maxProseWidth` waits for the next Session.

## Interfaces

Consumes (exists at this ticket's base):
- The list and table drawing of `apps/cli/src/adapters/input/tui/markdown.rs`, the links of `reply_links.rs`, and the watch on the settings files that the status line has (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen and classic at 120x40, when a reply holds a table directly under an item, one indented into an item, one in a nested list and one after a blank line, an item `# Title`, a list of 400 items, and `http://localhost:3000` followed by Chinese, Japanese and Korean text, by a full-width bracket and by a full stop, then the cells, the link spans and the address that a click opens are recorded. Verify: the new fixture tests/fixtures/terminal/reply-blocks-in-lists-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each table, then it is drawn as recorded and wraps its cells in the width that is left for it. Verify: a test at the terminal seam compares the fixture; the case of `tests/fixtures/terminal/list-continuation-120x40.json` that records the old form names the new one.
- [ ] AC3 Given the long list, then every item is there. Given the heading item, then it is drawn as recorded. Verify: the same test.
- [ ] AC4 Given each address, then the link ends where the recording ends it, for the OSC 8 span, for a click and for a double click. Verify: a test for each of the three.
- [ ] AC5 Given `maxProseWidth` changed in a settings file while the shell runs, then the next frame wraps the replies at the new width, in the recorded time. Verify: a test at the adapter seam changes the file.
- [ ] AC6 The ledger row of R13 cites the fixture and tests and loses these parts of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: reply/blocks-in-lists.
Touches shared: `markdown.rs`.
Out of scope: bold and italic (140), tables that scroll sideways (158), and the screen-reader's sentences for a table.

## Open questions

None.
