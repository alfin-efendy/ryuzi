---
id: f02-terminal-interaction/22
type: story
title: "Replies and wide characters take the reference's cells"
status: ready-for-agent
blocked_by: []
covers: [R13, R14]
areas: [screen/reply-cells]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Replies and wide characters take the reference's cells

## Outcome

Replies are drawn as rendered Markdown (headings, lists, quotes, tables, code) with the reference's wrapping by cells, and their prose wraps at `maxProseWidth`. Wide characters, emoji sequences and combining marks take the reference's cells in the draft, the transcript and the header. Demo path: Draw a reply of headings, lists, quotes, tables and code, and a draft of wide characters, and compare with the recordings.

## Why

R13 is partial: `tests/fixtures/terminal/reply-wrap-and-markdown-more-120x40.json` and `tests/fixtures/terminal/reply-quote-depth-and-cells-120x40.json` are compared by no test, and `maxProseWidth` is not read. R14 is partial: `tests/fixtures/terminal/editor-hint-graphemes-120x40.json` is compared by no test. Spec: f02-terminal-interaction R13, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R13: Replies are drawn as rendered Markdown (headings, lists, quotes, tables, code) with the reference's wrapping by cells, and their prose wraps at `maxProseWidth`. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 R14: Wide characters, emoji sequences and combining marks take the reference's cells in the draft, the transcript and the header. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 The ledger rows of R13, R14 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/reply-cells.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
