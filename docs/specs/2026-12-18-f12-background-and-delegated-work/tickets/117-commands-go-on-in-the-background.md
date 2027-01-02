---
id: f12-background-and-delegated-work/117
type: story
title: "A running command goes on when its Session moves to the background"
status: ready-for-agent
blocked_by: []
covers: [R34, R49]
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

Ryuzi ends the command with the shell, and the recordings let it go on: "The command wrote its 40th and last line after the shell had exited: it kept running" (`tests/fixtures/background/exit-dialog-kinds-120x40.json`, move-shell; `tests/fixtures/background/slash-background-state-120x40.json`, work). Spec: f12-background-and-delegated-work R34, R49.

product-parity/D3 settles that the command goes on, and D27 who owns it then: the worker that hosts the background Session. Each command runs in a Windows job object that ends its process tree with the last handle, so the shell gives the worker that handle, the process handle, the read end of the output and the facts of the task before it leaves. A new ADR records this and amends ADR 0089.

2.1.353 adds: "Fixed background commands being stopped when the terminal is closed while a session is still moving to the background".

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- `the worker of a background Session owns the background commands that the shell handed over`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/background/handover-commands-358.json holds the three ways of moving, the console closed during the move, the refused moves, `CLAUDE_CODE_DISABLE_BG_EXIT_HANDOFF`, and the command stopped from the background Session, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a background command that runs, when the Session moves by `/background`, by Left or by `Move to background and exit`, then its process goes on without a gap in its output, the output file is in the background Session's folder, and the Model hears of its end within a second in a Turn of its own, as recorded: the status is `completed`, the summary ends with `(exit code -1)` and the output file ends with `[process exited while detached; exit code unknown]` (move-slash, move-left, move-exit). Verify: a test per way compares those cases.
- [ ] AC3 Given the background Session, then `/tasks` lists the command with its start time, `x` and TaskStop end its whole process tree, and `stop` and `rm` of the Session end it (D31; the reference's do not). A time limit that it had in the shell still holds, and it gets no new one: in the reference's shell the `timeout` of the call stopped nothing (timeout, timeout-stay). Verify: a test per way looks for the child processes.
- [ ] AC4 Given a handle that the worker cannot take, or a worker that ends before it confirmed, then the command ends with the shell and the Model is told as today. At no time do two processes own the command, and none is left without an owner. Given a service that does not answer, then the move is refused with the recorded words, the Session stays open and the command goes on in the shell (D32; refused-daemon-slow has the words). Verify: tests with a fault at each step of the handover, and one with a service that does not answer.
- [ ] AC5 Given a terminal that is closed during the move, then the command is handed over and goes on, whether the console closes 0, 200, 1000 or 3000 ms after the Enter, and the Session stays in its job (close-0 to close-exit-200). A console that closes with no move ends the command (close-idle). Verify: a test closes the console at each step.
- [ ] AC6 Given `RYUZI_DISABLE_BG_EXIT_HANDOFF` set to a true value, then `/background` and the exit question move the Session and the command as without it, with the same words, as the reference does with 1 and with `true` (disabled-slash, disabled-true, disabled-exit). Verify: a test with the variable set compares those cases.
- [ ] AC7 The new ADR names the owner, what is handed over, and what happens at each failure, and amends ADR 0089. Verify: `make docs-check` passes, and the ADR is read in review.
- [ ] AC8 The ledger rows of R34 and R49 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes. The screens are compared at AS2.

## Edge cases to pin

- Three commands at once, one of which ends during the move. A command that ended before the move is told of in the shell, with its real exit code (three).
- A command that waits for input on stdin: it has none, as today, and reads the end of input at once (three).
- A moved call to a tool server ends with the shell, as recorded (move-mcp).
- A move that is refused at once leaves the command at work in the shell (refused-jobs).
- A service that does not answer refuses the move after 45 s. The reference then stops the command and tells the Model that it was stopped (refused-daemon-slow). AC4 does not follow this. With `Move to background and exit` the shell exits with the reason and the command ends, as in the reference (refused-exit-daemon-long).
- The reference answers `x`, TaskStop, `stop` and `rm` as done for a command that moved, and a Git Bash loop goes on (view-tasks, view-taskstop, view-ctrlx, cli-stop, cli-rm). AC3 does not follow this.

## Scope

Owns: handover/commands.
Touches shared: the worker and the jobs of ADR 0089, and the command runner in `crates/ryuzi-engine/src/adapters/output/tools.rs`.
Out of scope: sub-agents and scheduled jobs (118); what cannot go along, and the question before it (119); macOS and Linux, where background Sessions do not run yet.

## Open questions

None.
