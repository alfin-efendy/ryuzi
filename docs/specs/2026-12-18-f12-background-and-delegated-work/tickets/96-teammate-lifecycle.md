---
id: f12-background-and-delegated-work/96
type: story
title: "Resume a stopped teammate and tell it what its work did"
status: ready-for-agent
blocked_by: [27, 57, 69, 94]
covers: [R19, R62]
areas: [teammate-lifecycle]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 96: Resume a stopped teammate and tell it what its work did

## Outcome

A message to a stopped teammate starts it again with its history, and a teammate hears when its own background command ends. Demo path: with agent teams on, start a teammate, stop it with `x`, ask the lead to message it, and see it answer from what it knew.

## Why

Ryuzi answers that a stopped teammate is not reachable, where the recording resumes it. A teammate is offered no Cron tool, is not told of the end of its own command, and loses the text of a Turn that failed. Spec: f12-background-and-delegated-work R19 and R62.

## Interfaces

Consumes (exists at this ticket's base):
- Teammates and their inboxes (from 27), the shutdown of a teammate (from 69) and the resume of a sub-agent (from 57).
- The senders of a message: `a sub-agent's SendMessage reaches the main conversation and its other sub-agents` (from 94).
Produces (exact, because later tickets and the ledger build on it):
- `a stopped teammate resumes on a message`

## Acceptance criteria

- [ ] AC1 What `team-in-process-120x40.json` leaves out is recorded: a job a teammate makes with CronCreate and where it runs, the end of a teammate's own background command while it is idle and while it works, and a Turn that fails after some text. Verify: a new recording `team-lifecycle-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 A SendMessage to a stopped teammate resumes it from its history as case `t-stop` records it. One that approved its shutdown does what the source does. Verify: a test in `apps/cli/tests/terminal_teams.rs` that replays the case.
- [ ] AC3 A teammate is offered the Cron tools as case `t-fail2` records them, and its job runs where AC1 recorded it. Verify: a unit test of the offer and one of a due job.
- [ ] AC4 The end of a background command reaches the teammate that started it, once, and wakes it as recorded. Verify: an engine test.
- [ ] AC5 The notice of a failed Turn carries the text the teammate had written. Verify: an engine test with a reply that breaks off.
- [ ] AC6 The ledger rows of R19 and R62 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam and conhost tests of `terminal_teams.rs` (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: teammate-lifecycle.
Touches shared: the messages, the sub-agents' launcher and the scheduled jobs.
Out of scope: a teammate's tool rows, which other work records now; panes of tmux and iTerm2; plan approvals; the TeammateIdle hook (F10); a shared task list (F05); the transcript files (F01).

## Hints (may be stale)

- The functions to change most are `deliver_to_team` in `application/tools/messaging.rs` and the teammate's loop in `application/tools/team.rs`.
- ADR 0093 describes the teammate's life. Source: chunk-azkw7jhh.js and chunk-9mrg4cy5.js.

## Open questions

None.
