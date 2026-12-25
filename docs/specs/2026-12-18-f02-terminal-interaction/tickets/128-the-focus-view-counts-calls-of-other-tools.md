---
id: f02-terminal-interaction/128
type: story
title: "The focus view counts calls of other tools"
status: ready-for-agent
blocked_by: [127]
covers: [R18]
areas: [focus-view/other-tools]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 128: The focus view counts calls of other tools

## Outcome

The focus view also sums up the calls of tools other than reads, commands and file changes. Demo path: turn on `/focus` and let the model read a file, call an unknown Skill and read again. The summary reads `Read 2 files, called 1 tool · 1 failed`.

## Why

In the focus view these calls keep the rows of the normal view, so the summary is not complete. The words are recorded. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R18.

## Interfaces

Consumes:
- A call of TaskStop, EnterWorktree or ExitWorktree is an entry of the transcript with its own row and result. (from 127)
- `tests/fixtures/terminal/grouped-other-tools-120x40.json`, variant `focus` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the focus view and a Turn with failed calls of TaskStop and ExitWorktree, then the summary has the recorded words: `Called 1 tool · 1 failed` for one and `Called 2 tools · 2 failed` for two. Verify: adapter tests replay the first two prompts of the variant `focus`.
- [ ] AC2 Given a Skill call with an unknown name between two reads, then one summary holds all three: `Read 2 files, called 1 tool · 1 failed`. Verify: replay the third prompt.
- [ ] AC3 While such calls run, the summary reads `Calling 1 tool…` or `Calling 2 tools…`. Verify: replay the recorded running frames.
- [ ] AC4 The completion row counts the hidden messages as recorded: 1, 3 and 3 for the three prompts. A Turn with only a TaskCreate call shows neither a summary nor a count. Verify: replay the completion rows and the fourth prompt.
- [ ] AC5 Ctrl+O still shows each call with its own row and result, and a click on a summary still opens what it stands for. Verify: replay the detailed frames of the variant, and `a_click_opens_what_the_focus_summary_stands_for` passes unchanged.
- [ ] AC6 The recorded summaries of reads, commands and file changes stay the same. Verify: the tests of R18 in `terminal_shell/focus.rs` pass unchanged.
- [ ] AC7 This ticket changes the terminal test target `terminal_shell`. `terminal_tool_rows`, `terminal_sessions`, `terminal_selection` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC8 R18 in the ledger names the new tests and loses this part of its gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the mock Provider (ADRs 0001 and 0083). The recording exists.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

- A file change beside such a call: follow the source and name the case in the ledger, because no recording shows it.
- A call that succeeds adds nothing to the `failed` count.

## Scope

Owns: focus-view/other-tools.
Changes most: `Frame::above_with` in `view.rs`, where the focus view builds its summary.
Touches shared: `counted` in `grouped.rs`.
Out of scope: the colours of the summary's counts, and the words outside the focus view.

## Hints (may be stale)

In the reference the count is `otherToolCount`, which `chunk-xghz0rbr.js` adds up for the focus view and `dR` in `chunk-d6s07s7y.js` writes. The summary of file changes starts at about line 2560 of `view.rs`.

## Open questions

None.
