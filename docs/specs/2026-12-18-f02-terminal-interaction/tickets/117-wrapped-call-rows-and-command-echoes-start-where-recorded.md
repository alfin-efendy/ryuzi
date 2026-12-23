---
id: f02-terminal-interaction/117
type: story
title: "Wrapped call rows and command echoes start where recorded"
status: ready-for-agent
blocked_by: [114]
covers: [R15, R22]
areas: [transcript/wrap-indent]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 117: Wrapped call rows and command echoes start where recorded

## Outcome

The second row of a long call and of a long slash command starts in the recorded column. Demo path: open a group whose Bash command takes two rows. The second row is indented by two cells. Then run a slash command with arguments that take two rows. Its second row starts in the first column.

## Why

`copy-soft-wraps-120x40.json` records both rows, and Ryuzi draws them in other columns. The recording was made for the copied text, so `terminal_selection` lists these rows as drawn differently and compares only the copy. Evidence: answer 8 of the spec verdict in the third final review. Spec: f02-terminal-interaction R15 and R22.

## Interfaces

Consumes:
- `view::call_rows` and the teammate view return laid rows that mark each wrap. (from 114)
- `Laid::wrapped`, which takes the indent of the rows after the first (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `wrapped-rows-120x40.json` in `tests/fixtures/terminal/` first, for the cases that `copy-soft-wraps-120x40.json` lacks. They are a wrapped call in the detailed transcript and in the classic renderer, a call of three rows, and a wrapped command echo. Record the echo in the classic renderer and after Ctrl+O. Verify: the fixture gives the rows of each case, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given the cases `bash`, `error`, `read` and `missing` of `copy-soft-wraps-120x40.json`, then each wrapped call breaks at the recorded word and its next row starts with two spaces. Verify: replay the step `call-wrap` of each case with its cells.
- [ ] AC3 Given the case `command` of that fixture, then the second row of the echo starts in the first column. A wrapped prompt that a person typed keeps its two cells. Verify: replay the step `echo-wrap` with its cells, and the prompt tests pass unchanged.
- [ ] AC4 The copied text of every case stays as recorded, and the background of an echo covers the recorded cells. Verify: the copy comparisons of `terminal_selection` pass unchanged.
- [ ] AC5 This ticket changes the terminal test target `terminal_selection`: the five cases leave the lists `drawn_apart` and `indented`. `terminal_tool_rows`, `terminal_screen_reader`, `terminal_sessions`, `terminal_default_renderer`, `terminal_composer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R15 and R22 in the ledger name the new tests, and R22 loses these two drawing differences. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Scope

Owns: transcript/wrap-indent.
Changes most: the `Entry::Tool` and `Entry::Submitted` arms of `Entry::laid` in `view.rs`.
Touches shared: `entry_roles`, which counts the rows of an echo.
Out of scope: table cells (118), the Workflow call row (114) and the folded rows of a group.

## Hints (may be stale)

The `Entry::Tool` arm calls `Laid::wrapped(title, width, "", "")`. The `Entry::Submitted` arm uses `ECHO_MARGIN` for prompts and commands.

## Open questions

None.
