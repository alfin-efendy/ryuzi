---
id: f02-terminal-interaction/115
type: story
title: "Screen-reader mode reads the background entries"
status: ready-for-agent
blocked_by: [113]
covers: [R40]
areas: [screen-reader/background-entries]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 115: Screen-reader mode reads the background entries

## Outcome

With `--ax-screen-reader`, Ctrl+O reads the text behind a teammate's message, a Workflow and a finished wait. Demo path: start `ryuzi --ax-screen-reader`, let a teammate send a message and press Ctrl+O. The reader reads the message, where today it reads only the row with `(ctrl+o to expand)`.

## Why

Family F12 added three kinds of entry: `PeerMessage`, `Workflow` and `Waiting`. `entry_lines` in `reader.rs` reads them in its last arm, which ignores whether the transcript is detailed. The row offers Ctrl+O, and Ctrl+O changes nothing. Evidence: finding 5 of the spec verdict in the third final review. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes:
- Text from outside the shell passes one filter before the shell adds its own colours and links. (from 113)
- `entry_lines` in `reader.rs` and the `tool:` and `tool error:` labels (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `screen-reader-background-entries-120x40.json` in `tests/fixtures/terminal/` first. Under `--ax-screen-reader`, record each of the three kinds before Ctrl+O, after it and after a second Ctrl+O, with a Workflow that fails and one that succeeds. Verify: the fixture gives the lines of each step, with build 2.1.337, the evidence id and the inputs. A kind that the comparator cannot be brought to is named in the fixture's `coverage` and in R40's gap.
- [ ] AC2 Given a message from a teammate or another Session, when Ctrl+O is pressed, then the reader reads its body as AC1 shows. Verify: an adapter test replays the case for `Entry::PeerMessage`.
- [ ] AC3 Given a Workflow, then its line starts with the label that AC1 shows and Ctrl+O reads its detail. The trace is `Ipe` in `chunk-cmp2kfjv.js`, which labels a tool's row `tool:` or `tool error:`. Verify: adapter tests of `Entry::Workflow` for a success and a failure.
- [ ] AC4 Given a wait that has ended, when Ctrl+O is pressed, then the reader reads what happened during the wait, as AC1 shows. Verify: an adapter test of `Entry::Waiting` while it waits and after it ended.
- [ ] AC5 `entry_lines` names every kind of entry, so that a new kind does not compile until somebody decides how it is read. Verify: the match has no catch-all arm.
- [ ] AC6 A message's body, a Workflow's detail and a wait's text pass the filter of 113. Verify: an adapter test with an ESC sequence in each.
- [ ] AC7 This ticket changes the terminal test target `terminal_screen_reader`. `terminal_workflow`, `terminal_teams`, `terminal_tool_rows`, `terminal_sessions`, `terminal_default_renderer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC8 R40 in the ledger names the new tests and loses the gap about these entries. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Scope

Owns: screen-reader/background-entries.
Changes most: `entry_lines` in `reader.rs`.
Touches shared: none.
Out of scope: how these entries look without screen-reader mode, and the teammate view.

## Open questions

None.
