---
id: f02-terminal-interaction/116
type: story
title: "A missing tool's error stays in the detailed transcript"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [transcript/missing-tool-error]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 116: A missing tool's error stays in the detailed transcript

## Outcome

Ctrl+O shows the error of a call to a tool that does not exist, also when the call followed a file change. Demo path: let the model write a file of 60 lines and then call `MultiEdit`. The error stands under the change. Press Ctrl+O: the whole file appears and the error is still there.

## Why

The error of a missing tool joins the entry of the change before it. In the detailed transcript `file_rows` builds the entry again from its first two rows and the whole change, and drops the error. The person then sees no sign that the call failed. Ticket 103 fixed this for screen-reader mode only. Evidence: finding 6 of the spec verdict in the third final review. Spec: f02-terminal-interaction R17.

## Interfaces

Consumes:
- `file_rows` in `view/results.rs`, and the entry of a change with its short and its full rows (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `missing-tool-after-change-120x40.json` in `tests/fixtures/terminal/` first: a Write of 60 lines followed by a call to an unknown tool, and the same after an Edit. Verify: the fixture gives the short rows, the detailed transcript, the result opened by a click and the classic renderer, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given AC1, when the detailed transcript is shown, then it holds the whole change and the error, in the order and with the glyphs recorded. Verify: adapter tests replay the Write and the Edit.
- [ ] AC3 Given the change opened by a click, and the classic renderer, then the rows match AC1. Verify: replay both cases.
- [ ] AC4 A change without a missing tool after it draws as before, and two missing tools after one change both keep their errors. Verify: the existing tests of `file_rows` pass unchanged, and a new test has two errors.
- [ ] AC5 This ticket changes the terminal test target `terminal_tool_rows`. `terminal_screen_reader`, `terminal_default_renderer`, `terminal_selection`, `terminal_sessions` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R17 in the ledger names the new test and loses this gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Scope

Owns: transcript/missing-tool-error.
Changes most: `file_rows` in `view/results.rs`.
Touches shared: none expected.
Out of scope: the wording of the error, and screen-reader mode (103).

## Hints (may be stale)

`conversation/running.rs` adds the error to the entry before it at about line 686. The error's rows start with `  ⎿ `. The test `a_missing_tools_error_after_a_change_is_read_without_its_glyph` covers the reader.

## Open questions

None.
