---
id: f02-terminal-interaction/127
type: story
title: "TaskStop and the worktree tools have their own rows"
status: ready-for-agent
blocked_by: []
covers: [R79]
areas: [transcript/own-tool-rows]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 127: TaskStop and the worktree tools have their own rows

## Outcome

The transcript names a call that stops a task or changes the worktree. Demo path: let the model call TaskStop with an unknown id. The transcript shows `● Stop Task` and the error under it, where it showed `Ran 1 call`.

## Why

`Ran 1 call` is Ryuzi's own wording. It does not say which tool ran or why it failed. The reference gives these tools rows of their own. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R79.

## Interfaces

Consumes:
- `tests/fixtures/terminal/grouped-other-tools-120x40.json`, variant `own` (existing).
- The row of a teammate that TaskStop stopped (existing).

Produces:
- A call of TaskStop, EnterWorktree or ExitWorktree is an entry of the transcript with its own row and result. (for 128)

## Acceptance criteria

- [ ] AC1 Record `own-tool-rows-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the rows of each case while the call runs, after it ended and in the detailed transcript, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a failed TaskStop, then the transcript shows `● Stop Task` and the error under it. Given a failed ExitWorktree, it shows `● Exiting worktree` and the whole error under it. Both stand between the groups before and after them. Verify: adapter tests replay the variant `own` of `grouped-other-tools-120x40.json`.
- [ ] AC3 Given a TaskStop or an ExitWorktree that succeeds, or any EnterWorktree, then its rows are those of AC1. Verify: adapter tests replay each case.
- [ ] AC4 The classic renderer and the screen-reader mode show these calls as AC1 records them. Verify: replay both.
- [ ] AC5 The row of a stopped teammate and the error of a tool that a deny rule removed stay as they are. Verify: their existing tests pass unchanged.
- [ ] AC6 This ticket changes the terminal test target `terminal_tool_rows`. `terminal_teams`, `terminal_screen_reader`, `terminal_sessions` and `terminal_walkthrough` still pass, and so does the target `background`. Verify: run them on conhost and report the results.
- [ ] AC7 R79 in the ledger names the new tests and loses this part of its gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases in fullscreen, and the first three also in the classic renderer and with `--ax-screen-reader`:

- TaskStop of a running background command.
- EnterWorktree in a Git repository, and ExitWorktree after it.
- TaskStop with an unknown id, alone.
- EnterWorktree outside a Git repository.
- One such call between two reads.

## Scope

Owns: transcript/own-tool-rows.
Changes most: the function in `conversation/running.rs` that turns an ended call into its entry.
Touches shared: `conversation/background.rs`, only if the row of a stopped command is drawn there.
Out of scope: the focus view (128), and what the three tools do.

## Hints (may be stale)

The row of a stopped teammate is built at about line 500 of `conversation/running.rs`, and `removed_by_rule` lists the three tools at about line 1410.

## Open questions

None.
