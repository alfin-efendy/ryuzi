---
id: f02-terminal-interaction/143
type: story
title: "The classic renderer prints every line of a reply once"
status: ready-for-agent
blocked_by: []
covers: [R6, R13]
areas: [screen/classic-scrollback]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 143: The classic renderer prints every line of a reply once

## Outcome

In the classic renderer, scrollback holds each line of a reply once, also after a retry, behind an open panel and with a tall table. Demo path: start the classic renderer, open `/status` while a long reply streams, close it and scroll up. No line is missing.

## Why

Two entries of the changelog name losses outside fullscreen. 2.1.349: "Fixed lines missing on screen outside fullscreen when a reply was retried after an API error, or arrived while `Ctrl+O` or a tall panel such as `/status` was open". 2.1.348: "Fixed tall tables losing or repeating text in scrollback outside fullscreen when their column widths changed while streaming". Ryuzi prints each entry once and cannot take it back (`apps/cli/src/adapters/input/tui/view/entries.rs`), and no test drives these cases. Spec: f02-terminal-interaction R6, R13.

## Interfaces

Consumes (exists at this ticket's base):
- The classic renderer's printed entries (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given a classic Session and a reply of 80 lines that the mock sends in parts, when Ctrl+O is pressed twice, `/status` is opened and closed, and a permission prompt opens and is answered while it arrives, then scrollback and screen together hold each line once and in order. Verify: a test at the terminal seam for each of the three reads the whole buffer.
- [ ] AC2 Given a stream that breaks after 40 lines and is retried, then the lines of the failed attempt and of the retry stand as `tests/fixtures/terminal/reset-then-retry-120x40.json` and a classic run of the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` record them. Verify: the classic run is added as tests/fixtures/terminal/classic-retry-scrollback-120x40.json, which also holds the finished buffer of AC3's table, and a test compares the retry.
- [ ] AC3 Given a table of 60 rows whose widest cell comes last, so that its columns widen while it streams, then the finished buffer holds each row once, in the widths that the fixture of AC2 records for it. Verify: a test at the terminal seam.
- [ ] AC4 Given the same at 80x24 and after a resize during the stream, then no line is missing. Verify: the tests of AC1 run at that size too.
- [ ] AC5 The ledger rows of R6 and R13 name the tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. The buffer of the console is read whole, not only the screen.

## Scope

Owns: screen/classic-scrollback.
Touches shared: none.
Out of scope: what the classic renderer keeps of compacted Turns (f07-context-and-memory/44).

## Open questions

None.
