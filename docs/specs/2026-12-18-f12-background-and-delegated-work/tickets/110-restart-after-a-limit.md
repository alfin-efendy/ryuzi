---
id: f12-background-and-delegated-work/110
type: story
title: "A command that a limit stopped may be started again"
status: ready-for-agent
blocked_by: []
covers: [R27, R34]
areas: [commands/limits]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 110: A command that a limit stopped may be started again

## Outcome

When a background command reaches its time limit, or is stopped because the computer runs out of memory while the Session is idle, the Model learns why and may start it again to go on waiting. Demo path: start a background command with a short `timeout` in print mode and read the notification.

## Why

The changelog changes the text at the time limit and the rule for low memory. Spec: f12-background-and-delegated-work R27, R34.

- 2.1.349, for cloud, `-p` and Agent SDK sessions: "when a background command reaches its two-hour limit, Claude can now keep waiting for a long job, or resume it". In Ryuzi print mode alone has this limit. The strings of 2.1.358: "It already had the longest `timeout` allowed, so do not restart it if it never ends by itself, like a server or a queue worker. Otherwise, restart it only to keep waiting for something that is still making progress or to carry on from where it stopped. Either way, report that it was stopped." Ryuzi says "do not run it again" (`DEADLINE_NOTE` in `crates/ryuzi-engine/src/application/tools/bash.rs`).
- 2.1.349: "Improved background commands that are stopped because memory runs low: Claude can now restart one to keep waiting for something or to resume a job". Ryuzi stops none. The source of 2.1.337 stops a background command under critical memory pressure when nobody typed for 30 minutes, no Turn and no delegated agent runs, and the command did not start within 30 minutes after an earlier such stop (chunk-apeq4vjx.js: "reaped under critical memory pressure after"). `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP`, in Ryuzi `RYUZI_DISABLE_BG_SHELL_PRESSURE_REAP`, turns it off.

Memory pressure cannot be made in the harness. What proves that part is the source, the strings and a test with a given memory state.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in print mode under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a background command with a short `timeout` and one with the longest `timeout` allowed reach their limit (the clock of the second is not waited for: the recording takes what the offer and the strings say), then the notification of the first is recorded. Verify: the new fixture tests/fixtures/background/background-deadline-358-print.json exists and names 2.1.358.
- [ ] AC2 Given a background command that its time limit stopped, then its notification says in Ryuzi's words: with a shorter limit than the longest, start it again with a longer one if the work needs it; with the longest, start it again only to go on waiting for something that makes progress or to carry on from where it stopped, and never for a command that does not end by itself; and report the stop in either case (ADR 0025). Verify: a test reads each fact for both limits.
- [ ] AC3 Given a system that reports critically low memory, when a shell has had no input for 30 minutes, no Turn and no delegated agent runs, then a running background command is stopped and its process tree is gone. In each other state it runs on, and the debug log names why. Verify: a test per condition with a given memory state and a controlled clock.
- [ ] AC4 Given such a stop, then the Model is told with the recorded summary, and Ryuzi's words say that the command did not fail, that memory ran low while the Session was idle, when it may be started again (as for the time limit, and not when it uses much memory), and how the person turns this off. Verify: a test reads each fact.
- [ ] AC5 Given `RYUZI_DISABLE_BG_SHELL_PRESSURE_REAP` set to a true value in Ryuzi's own environment, then no command is stopped for memory. Verify: a test with the variable set and unset.
- [ ] AC6 The ledger rows of R27 and R34 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS1 and AS3 of the root spec: the executable in print mode with a fresh profile, its stream and the requests to the mock Provider. The memory state is given to the engine in its tests.

## Scope

Owns: commands/limits.
Touches shared: the notification of a background command's end.
Out of scope: the limit itself and the `timeout` member (f08-actions-and-tools/02); a Monitor, which has a limit of its own; retiring an idle background Session at low memory (121).

## Hints (may be stale)

What the reference calls critical on Windows is not in the modules: its runtime raises the event. Ryuzi reads the system's own low-memory signal (`CreateMemoryResourceNotification`).

## Open questions

None.
