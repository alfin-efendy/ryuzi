---
id: f02-terminal-interaction/99
type: story
title: "Open a reopened Session's file results as they open live"
status: ready-for-agent
blocked_by: []
covers: [R17, R80]
areas: [screen/replayed-file-results]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 99: Open a reopened Session's file results as they open live

## Outcome

After `--resume`, `/resume` or `/tui`, a long Write, a large Edit and a failed Edit look as they did when they ran. A click opens them in place, and Ctrl+O shows them whole. Demo path: let the Model write 60 lines, exit, run `--resume <id>`, click the `… +50 lines` row and then press Ctrl+O.

## Why

The replay of a journal never builds `Entry::FileChange` or `Entry::FileError`. A long Write stays at `… +N lines`, where a click and Ctrl+O do nothing. A diff over the limit is drawn whole, and a failed Edit reads `Did not run 1 call`. Evidence: finding 3 of the second final review. Spec: f02-terminal-interaction R17, R80.

## Interfaces

Consumes (exists at this ticket's base):
- `transcript` in `conversation.rs`, which draws a reopened Session, `Call::done` in `conversation/running.rs`, and `Recorder::recorded_change` (existing).
- `Entry::FileChange` and `Entry::FileError` in `view.rs` and the click predicate `results::expandable` (existing).
- The live recordings `short`, `sixty`, `classic`, `over`, `edit`, `long`, `huge`, `error` and `wide` of `tests/fixtures/terminal/result-kinds-120x40.json` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `replayed-results-120x40.json` in `tests/fixtures/terminal/` first. Run the calls of the cases `sixty`, `over`, `edit`, `huge`, `error` and `wide` of `result-kinds-120x40.json` in one Session each. Leave it and open it again with `--resume <id>`, with `/resume` from another Session, and with `/tui classic` followed by `/tui fullscreen`. After each reopening take a snapshot, click the result, click it again, and press Ctrl+O twice. Add one reopening in classic and one with `/focus` on. Verify: the fixture gives the rows, the style runs and the click cells per snapshot, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a reopened Session, then the rows of a Write, an overwrite, an Edit and an Edit over the limit equal AC1's before any click, with the same `… +N lines` rows. Verify: replay AC1 in `terminal_tool_rows`, and compare the entry that the replay builds with the live one in an adapter test for each call.
- [ ] AC3 Given those rows, then a click opens and closes the entry as in AC1, and only where AC1 shows it. The trace: the click predicate in `chunk-95501bc6.js` calls the tool's `isResultTruncated` with the saved `toolUseResult`, whatever path opened the Session. Verify: replay the clicks of AC1, with `short` and `edit` as controls that open nothing.
- [ ] AC4 Given a failed Edit whose saved result is an error, then the reopened Session shows the row and the error the live one shows, a click opens the full error past the limit, and `Did not run 1 call` no longer stands for it. The trace: for an error the predicate calls `I3a` in `chunk-qftsjrr2.js` on the saved content. A denied, declined or interrupted call keeps the rows it has today. Verify: replay `error` of AC1, and test a declined and an interrupted Edit as controls.
- [ ] AC5 Given those Sessions, then Ctrl+O shows the whole content with the full path in both renderers, and a second Ctrl+O returns to the folded rows. With `/focus` on, the summary counts the added and removed lines as AC1 does. Verify: replay AC1 in fullscreen and classic.
- [ ] AC6 A journal without a recorded change for a call, and a file that has changed or gone since, are drawn as they are today and stop nothing. The replay adds nothing to the Session's count of changed lines. Verify: adapter tests with a removed file, a missing record and the `/status` counts before and after `/resume`.
- [ ] AC7 This ticket changes the terminal test targets `terminal_tool_rows` and `terminal_sessions`. `terminal_selection`, `terminal_shell`, `terminal_scrolling` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC8 R17 and R80 in the ledger name the new tests and lose this part of their gaps. R18's gap loses `a resumed Session's file changes` if AC5 compares them. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness and the loopback mock Provider (ADRs 0001 and 0083), and adapter tests over a journal written by the test. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Scope

Owns: screen/replayed-file-results.
Changes most: `transcript` in `conversation.rs`.
Touches shared: `Call::done` in `conversation/running.rs`, which returns the short form for a replay, and the live branch that builds both entries, so that one function serves both.
Out of scope: grouped calls, `!` output, new journal records, notebook edits, and the rows of declined calls.

## Hints (may be stale)

`transcript` calls `call.done(&change, None)` and keeps only the rows. Without a `SessionUsage`, `done` returns before the limit of 4000. The live branch in `Running` takes `call.tool_path` and strips `<tool_use_error>` with `tool_error`.

## Open questions

None.
