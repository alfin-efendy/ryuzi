---
id: f12-background-and-delegated-work/109
type: story
title: "Ctrl+B moves a waiting sub-agent to the background"
status: ready-for-agent
blocked_by: []
covers: [R11, R34]
areas: [subagents/ctrl-b]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 109: Ctrl+B moves a waiting sub-agent to the background

## Outcome

While the shell waits for a sub-agent, a hint offers Ctrl+B, and the key lets the sub-agent go on in the background and gives the Turn back. Demo path: let the Model launch a sub-agent with `run_in_background` false, press Ctrl+B and see `Backgrounded agent` in its row.

## Why

The recording shows `(ctrl+b to run in background)` under a waiting sub-agent (`tests/fixtures/background/agent-switches-120x40.json`), and Ryuzi draws it for a command alone. The move itself exists: with `RYUZI_AUTO_BACKGROUND_TASKS` a waiting sub-agent goes to the background after 120 s. Nothing records the key. Spec: f12-background-and-delegated-work R11, R34.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when Ctrl+B is pressed while one sub-agent, two sub-agents, a fork and a sub-agent beside a running command are waited for, then the hint, the rows, the call's result, the next request and the end's notification are recorded. Verify: the new fixture tests/fixtures/background/ctrl-b-sub-agent-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a sub-agent that a call waits for, then the recorded hint stands under its rows, in place and words. Given `RYUZI_DISABLE_BACKGROUND_TASKS`, then there is no hint and the key does nothing to it. Verify: tests compare the fixture and agent-switches-120x40.json.
- [ ] AC3 Given Ctrl+B, then the sub-agent goes on without a new request of its own, its call is answered as a background launch, the Turn goes on, and its end is told once. Verify: a test compares the fixture and counts the requests.
- [ ] AC4 Given a second call in the same reply that waits for the sub-agent's call to end, then the key acts as recorded, and no call runs twice. Verify: a test compares the fixture.
- [ ] AC5 The ledger rows of R11 and R34 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- A permission question of the sub-agent is open: the key is the question's.
- A nested sub-agent that its parent waits for never moves.

## Scope

Owns: subagents/ctrl-b.
Touches shared: the keybinding action `task:background` (f02-terminal-interaction R57).
Out of scope: moving a tool server's call with the key (f02-terminal-interaction/184); a prompt that is sent at once while a sub-agent is waited for (f02-terminal-interaction/186); print mode, which has no keys; the move by time, which exists.

## Open questions

None.
