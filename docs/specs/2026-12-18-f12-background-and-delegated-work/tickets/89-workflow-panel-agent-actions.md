---
id: f12-background-and-delegated-work/89
type: story
title: "View, restart and filter a run's agents in the workflow panel"
status: ready-for-agent
blocked_by: [88]
covers: [R71]
areas: [workflow-panel-agents]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 89: View, restart and filter a run's agents in the workflow panel

## Outcome

Inside a run a person can restart an agent and filter the list. Demo path: open a run in `/workflows`, press Right, choose an agent and press `r` to run it again.

## Why

Ryuzi's view of a run moves between phases alone. The recorded footer offers Enter, `r` and `f` on its agents. Spec: f12-background-and-delegated-work R71.

## Interfaces

Consumes (exists at this ticket's base):
- `the workflow panel stops, pauses and saves a run` (from 88).
- An agent's journal and the run's record (exist already).
Produces (exact, because later tickets and the ledger build on it):
- `the workflow panel restarts and filters agents`

## Acceptance criteria

- [ ] AC1 The actions are recorded: `r` on a running, an ended and a failed agent, and every step of `f`, with the requests a restart sends. Verify: a new recording `workflow-panel-agents-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 The pointer that chooses the agent for `r` moves as `workflow-browser-120x40.json` records. Verify: a unit test beside `workflow_browser.rs` that compares the screens.
- [ ] AC3 `r` runs the agent again as AC1 recorded, and the script gets one result for the call. Verify: an engine test that counts the requests and the results of a restarted call.
- [ ] AC4 `f` filters the agents as recorded and leaves the run as it is. Verify: a unit test for each filter.
- [ ] AC5 The ledger row of R71 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam, and the engine's workflow runtime on the offline Provider.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: workflow-panel-agents.
Touches shared: the workflow runtime's control of an agent.
Out of scope: choosing an agent and opening its view, which the branch `fix/subagents-and-workflows` builds (2026-12-26; where it has not landed yet, build only the pointer that `r` and `f` need); the actions on a run (88); the keys j, k and Space (F02); restarting an agent of an ended run, unless AC1 shows it.

## Hints (may be stale)

- The functions to change most are `Browser::key` and `view_rows` in `apps/cli/src/adapters/input/tui/conversation/workflow_browser.rs`.

## Open questions

None.
