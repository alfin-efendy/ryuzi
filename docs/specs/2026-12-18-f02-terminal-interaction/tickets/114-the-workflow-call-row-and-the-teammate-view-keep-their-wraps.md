---
id: f02-terminal-interaction/114
type: story
title: "The Workflow call row and the teammate view keep their wraps"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [transcript/background-wraps]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 114: The Workflow call row and the teammate view keep their wraps

## Outcome

A copy over a wrapped Workflow call row or a wrapped prompt in a teammate's view gives one line, as it does for other tool rows. A URL that wraps there opens from both rows. Demo path: start a Workflow whose arguments take two rows, drag over both and paste. The arguments come back without a line break.

## Why

Family F12 added these rows while tickets 101 and 106 were built, so they cut their text without recording where it wraps. A copy gets a line break that the text does not have, and a click on a URL that wraps does not open the whole URL. Evidence: finding 4 of the spec verdict in the third final review. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes:
- `Laid::wrapped`, which wraps a text and marks each continuation row (existing).
- The copy and the URL lookup, which both follow those marks (existing).

Produces:
- `view::call_rows` and the teammate view return laid rows that mark each wrap. (for 117)

## Acceptance criteria

- [ ] AC1 Record `background-wraps-copy-120x40.json` in `tests/fixtures/terminal/` first: a drag over a wrapped Workflow call row, and over a wrapped prompt and a wrapped reply in a teammate's view. Verify: the fixture gives the copied text and the screen of each case, with build 2.1.337, the evidence id and the inputs. A case that the comparator cannot be brought to is named in the fixture's `coverage`, and the test then expects the unwrapped text.
- [ ] AC2 Given a wrapped Workflow call row, when it is copied, then the text matches AC1. Its rows on the screen stay as recorded in `workflow-shell-120x40.json` and `team-in-process-120x40.json` in `tests/fixtures/background/`. Verify: an adapter test copies the rows, and the existing tests against both fixtures pass unchanged.
- [ ] AC3 Given a wrapped prompt, typed line or reply in the teammate view, when it is copied, then the text matches AC1. Verify: an adapter test for each of the three.
- [ ] AC4 Given a URL that wraps in either place, when either row is clicked with Ctrl, then the shell opens the whole URL. Verify: an adapter test clicks both rows with the stand-in opener.
- [ ] AC5 This ticket changes the terminal test target `terminal_selection`, where one launch copies a wrapped Workflow call row. `terminal_workflow`, `terminal_teams`, `terminal_tool_rows`, `terminal_sessions`, `terminal_default_renderer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R22 in the ledger names the new tests and loses the gap about these rows. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083), raw SGR mouse reports and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Scope

Owns: transcript/background-wraps.
Changes most: `view::call_rows` in `view.rs`.
Touches shared: the `Entry::Workflow` arm of `Entry::laid`, `conversation/running.rs` where it calls `call_rows`, and `view_rows` in `conversation/teammates.rs`.
Out of scope: what these rows say and where they stand, which family F12 owns.

## Hints (may be stale)

`call_rows` cuts the arguments with `wrap::hard` under the opening parenthesis. `Laid::wrapped` takes the first row's prefix and the indent of the others. `view_rows` also uses `wrap::hard`, and `shell.rs` turns its rows into laid rows with `.into()` at about line 3048.

## Open questions

None.
