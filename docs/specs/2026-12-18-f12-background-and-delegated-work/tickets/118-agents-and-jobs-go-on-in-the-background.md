---
id: f12-background-and-delegated-work/118
type: story
title: "Sub-agents and scheduled jobs go on when a Session moves to the background"
status: ready-for-agent
blocked_by: [102, 117]
covers: [R49, R73]
areas: [handover/agents]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 118: Sub-agents and scheduled jobs go on when a Session moves to the background

## Outcome

A background sub-agent and a scheduled job of a Session that moves to the background go on there, also after the background Session was restarted. Demo path: start a background sub-agent, run `/background`, and see it under the Session with `ryuzi attach <id>`.

## Why

In the recordings a sub-agent asks the Provider again from the background Session about a second after the shell's exit, and a job of every minute fires there at its next two matches (`tests/fixtures/background/exit-dialog-kinds-120x40.json`, move-agent and move-cron). Ryuzi ends both with the shell and tells the Model. Spec: f12-background-and-delegated-work R49, R73.

The changelog adds two faults that this ticket must not have: 2.1.341 "Fixed finished subagents not getting your messages after you move a session to the background", and 2.1.341 "Fixed scheduled tasks sometimes running in several sessions at once, or not running in a background session that was restarted". In Ryuzi a job that is not durable lives in the process alone.

## Interfaces

Consumes (exists at this ticket's base):
- `an ended or stopped sub-agent goes on from its transcript in a later process` (from 102)
- `the worker of a background Session owns the background commands that the shell handed over` (from 117)
Produces (exact, because another ticket builds on it):
- `what of a Session's work goes along to the background and what ends`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a sub-agent has ended before the move and the Model sends it a message in the background Session, and when a background Session with a job of every minute crashes, is stopped and woken, and is restarted with `respawn`, then the requests and the times of the job's runs are recorded. Verify: the new fixture tests/fixtures/background/handover-agents-and-jobs-358.json exists and names 2.1.358.
- [ ] AC2 Given a background sub-agent at work, when the Session moves, then it goes on in the background Session from its last request, once, with its Model, effort, mode and worktree, and its end is told there. The call that it was in when the shell left is not run a second time: its history says that it may have run. Verify: a test compares move-agent and counts the requests and the effects.
- [ ] AC3 Given a sub-agent that had ended before the move, when the Model sends it a message in the background Session, then it is resumed with its history. Verify: a test sends one by name and one by ID.
- [ ] AC4 Given a recurring and a one-shot job of the Session, when it moves, then they run in the background Session at their next matches with the same offsets, and never in the shell. Verify: a test compares move-cron on a controlled clock.
- [ ] AC5 Given a background Session with jobs, when its process is restarted after a crash, a wake or `respawn`, then each job runs at its next match, once, and a one-shot job whose time passed is told as missed. Verify: a test per kind of restart.
- [ ] AC6 Given a copy of a Session whose first one still runs, then a job runs in one of the two. Verify: a test lets both run for three matches and counts.
- [ ] AC7 Given a handover that is refused, then the shell goes on with both as before. Verify: a test with a service that refuses.
- [ ] AC8 The ledger rows of R49 and R73 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes. The screens are compared at AS2.

## Edge cases to pin

- A sub-agent that waits for a permission: the question stands in the background Session.
- A nested sub-agent goes with its parent.
- A durable job stays with its file and its lock.

## Scope

Owns: handover/agents.
Touches shared: the sealed file of a job that holds what goes along (ADR 0089).
Out of scope: teammates and observers, which end with the shell; workflows and Monitors, which end as recorded (119); the worktree of the Session itself (119).

## Open questions

None.
