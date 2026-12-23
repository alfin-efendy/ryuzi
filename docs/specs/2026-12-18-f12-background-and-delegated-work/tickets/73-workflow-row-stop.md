---
id: f12-background-and-delegated-work/73
type: story
title: "Stop a workflow run from its row with x"
status: ready-for-agent
blocked_by: [53, 59]
covers: [R66]
areas: [workflow-shell]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 73: Stop a workflow run from its row with x

## Outcome

Demo path: start a workflow whose agent is held, press Down to select its row under the composer, press x, and see the call's row turn to `✘ Stopped`, the mode row offer `x to clear`, and the next prompt tell the Model that the run was stopped by the user.

## Why

The owner's smoke test of 2026-12-23 could not open a running workflow with Down. The hot fix smoke-workflow made Down, Up, Escape and Enter work on the runs' rows, and left out the reference's `x to stop`: the mode row says `enter to view` alone. Stopping a run exists through TaskStop (ticket 59) and in `/workflows`, but not from the row. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- The runs' rows under the composer with Down, Up, Escape and Enter (`conversation/workflows.rs`, `selected()`, `select_next()`, `unselect()`), and the mode row `WORKFLOW_FOCUSED` (`background_panel.rs`), from the hot fix smoke-workflow.
- The stop of a run and its agents through TaskStop, and the notification a stopped run gives (from 59).
Produces (exact, because later tickets and the ledger build on it):
- `ledger row R66 names the stop from the row in its proof; the row stays partial`

## Acceptance criteria

- [ ] AC1 With a running run's row selected, the mode row says `enter to view · x to stop`, and x stops the run and its agents. The call's row then says `✘ Stopped in <time> · <N> agent(s)`, the run's row stays selected with its counts, and the mode row says `enter to view · x to clear`. Verify: an AS2 test on conhost (ADR 0001) that compares the screens `down` and `stop` of case `t-stop` in `tests/fixtures/background/workflow-shell-120x40.json`, with no mapping of `x to stop` left in the test's `settled()`.
- [ ] AC2 The next prompt carries the stop as the recording shows it. The transcript shows `● Task "<description>" was stopped by the user` above the reply. The request carries the notification with status `killed` and that summary. The call's row says `/workflows to view dynamic workflow runs` once the run's row has left, 30 s after the end. Verify: the conhost test of AC1 goes on through the screens `again` and `later` and checks request 4 of the mock.
- [ ] AC3 x on a stopped, failed or completed run's row clears that row, as the comparator's source does. Any other key leaves the rows to the composer as before. Verify: a unit test in `apps/cli/src/adapters/input/tui/conversation/workflows/tests.rs` names the source function it follows.
- [ ] AC4 The ledger row of R66 names the new proof and the stop from the row is out of its gap; the stop chord for runs stays in it. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

An AS2 test on conhost (ADR 0001) in `apps/cli/tests/terminal_workflow.rs`, which compares the screen, and the unit seam of `conversation/workflows/tests.rs`.

The recording exists; do not record again. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: workflow-shell: the x key on the runs' rows and the mode row's words.
Touches shared: the shell's background key handling (`conversation/background.rs`).
Out of scope: the stop chord for runs and any keybinding action (F02), the TaskStop path itself (59), `/workflows`.

## Hints (may be stale)

- `conversation/background.rs::workflow_input` takes Down, Up, Escape and Enter when a run's row is selected. x belongs there.
- `background_panel.rs::WORKFLOW_FOCUSED` is the mode row; `view.rs` hides the composer's cursor when the footer starts with it.
- The run's stop that TaskStop uses is in the engine's workflow code (ticket 59); `/workflows`' stop key may already call it from the shell.
- `apps/cli/tests/terminal_workflow.rs::down_moves_between_the_runs_rows_under_the_composer` is the hot fix's test, and `settled()` maps the recording's `enter to view · x to stop` to `enter to view`.

## Open questions

None.
