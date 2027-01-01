---
id: f12-background-and-delegated-work/117
type: story
title: "A running command goes on when its Session moves to the background"
status: ready-for-agent
blocked_by: []
covers: [R49, R73]
areas: [handover/commands]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 117: A running command goes on when its Session moves to the background

## Outcome

A background command that runs when `/background`, Left or the exit question moves the Session keeps running, and the background Session hears of its end. Demo path: start a command of a minute in the background, run `/background`, and read its last line in the output file and its notification in `ryuzi attach <id>`.

## Why

Ryuzi ends the command with the shell, and the recordings let it go on: "The command wrote its 40th and last line after the shell had exited: it kept running" (`tests/fixtures/background/exit-dialog-kinds-120x40.json`, move-shell; `tests/fixtures/background/slash-background-state-120x40.json`, work). Spec: f12-background-and-delegated-work R49, R73.

product-parity/D3 settles that the command goes on, and D27 who owns it then: the worker that hosts the background Session. Each command runs in a Windows job object that ends its process tree with the last handle, so the shell gives the worker that handle, the process handle, the read end of the output and the facts of the task before it leaves. A new ADR records this and amends ADR 0089.

2.1.353 adds: "Fixed background commands being stopped when the terminal is closed while a session is still moving to the background".

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- `the worker of a background Session owns the background commands that the shell handed over`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the terminal is closed 200 ms after `/background` with a command at work, and when the move is refused because the service is gone, then what happens to the command and what the Model is told are recorded. Verify: the new fixture tests/fixtures/background/handover-commands-358.json exists and names 2.1.358.
- [ ] AC2 Given a background command that runs, when the Session moves by `/background`, by Left or by `Move to background and exit`, then its process goes on without a gap in its output, the output file is in the background Session's folder, and the Model hears of its end within a second in a Turn of its own, as recorded. Verify: a test per way compares move-shell and work.
- [ ] AC3 Given the background Session, then `/tasks` lists the command with its start time, `x` and TaskStop end its whole process tree, its own time limit still holds, and `stop` and `rm` of the Session end it. Verify: a test per way looks for the child processes.
- [ ] AC4 Given a handle that the worker cannot take, or a worker that ends before it confirmed, then the command ends with the shell and the Model is told as today. At no time do two processes own the command, and none is left without an owner. Verify: tests with a fault at each step of the handover.
- [ ] AC5 Given a terminal that is closed during the move, then the command is either handed over or ended, as recorded, and the Session stays in its job. Verify: a test closes the console at each step.
- [ ] AC6 Given `RYUZI_DISABLE_BG_EXIT_HANDOFF` set to a true value, then commands end with the shell, and the exit question and `/background` say so. Verify: a test with the variable set.
- [ ] AC7 The new ADR names the owner, what is handed over, and what happens at each failure, and amends ADR 0089. Verify: `make docs-check` passes, and the ADR is read in review.
- [ ] AC8 The ledger rows of R49 and R73 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes. The screens are compared at AS2.

## Edge cases to pin

- Three commands at once, one of which ends during the move.
- A command that waits for input on stdin: it has none, as today.
- A moved call to a tool server ends with the shell, as recorded (move-mcp).

## Scope

Owns: handover/commands.
Touches shared: the worker and the jobs of ADR 0089, and the command runner in `crates/ryuzi-engine/src/adapters/output/tools.rs`.
Out of scope: sub-agents and scheduled jobs (118); what cannot go along, and the question before it (119); macOS and Linux, where background Sessions do not run yet.

## Open questions

None.
