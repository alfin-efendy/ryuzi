---
id: f12-background-and-delegated-work/104
type: story
title: "A message moves only an old command, and a sub-agent stops what it started"
status: ready-for-agent
blocked_by: []
covers: [R7, R8, R19, R29]
areas: [subagents/stops]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 104: A message moves only an old command, and a sub-agent stops what it started

## Outcome

A message to a working sub-agent leaves its command alone until it has run for a minute, a sub-agent can stop its own background work, and a stopped one leaves no program behind. Demo path: send a message to a sub-agent whose command runs for 20 s and see the command end in its call.

## Why

The changelog changes what was built, and three of its faults are in Ryuzi's code. Spec: f12-background-and-delegated-work R7, R8, R19, R29.

- 2.1.352: "Changed commands over a minute old to move to the background when a subagent has a message", and not in `claude -p`. Ryuzi moves a command after two seconds (`move_command` in `crates/ryuzi-engine/src/application/tools/messaging.rs`).
- 2.1.348: a slow commit or push moved to the background, "where a failing commit hook could erase Claude's next edits".
- 2.1.349: "Fixed subagents being unable to stop the background agents they started". Ryuzi's TaskStop reaches nothing from a sub-agent (`stoppable` in `crates/ryuzi-engine/src/application/tools/shell_control.rs`; ADR 0058 as amended 2027-01-01).
- 2.1.352: "Fixed programs started by a stopped subagent staying alive, and a subagent's result getting lost after another agent messaged it". The run of a background sub-agent leaves its commands to the task loop (`crates/ryuzi-engine/src/application/tools/agent.rs`).
- 2.1.353: finished commands and results went missing at the stop chord.
- 2.1.354: after a No, sub-agents are "less likely to look for another way to do it". Ryuzi tells them to "Try another way to do your task" (`REFUSED` in `crates/ryuzi-engine/src/application/tools/turn_loop.rs`).

The ledger row of R8 adds a recorded row: a sub-agent that the Model's TaskStop stopped shows `stopped` at once and is told of as `Agent "…" was stopped by Claude` (`tests/fixtures/background/subagent-row-ends-120x40.json`, taskstop-x-run-1).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the shell, when a message goes to a sub-agent whose command has run for 20 s and for 70 s, to one whose command has run for 20 s and goes on for another 70 s, and to one whose `git commit` has run for 70 s, when a sub-agent launches a background command and a sub-agent and calls TaskStop for each and for work that is not its own, and when the person refuses a call of a sub-agent, then the answers, the rows and the next requests are recorded. Verify: the new fixture tests/fixtures/background/message-moves-and-owned-stops-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a message for a sub-agent whose command has run for less than 60 s, then the command stays in its call, and the message is in the request after it. Whether a command that passes 60 s while the message waits moves then is what the recording shows. Given 60 s or more when the message comes, then the command moves as today, or stays where the recording keeps it, as for a commit or a push. Print mode moves none. Verify: tests on a controlled clock at 59 s and 60 s, and the fixture.
- [ ] AC3 Given a sub-agent's TaskStop, then it stops a background command, a Monitor or a sub-agent that this sub-agent started, at any depth below it, with the recorded result. Work of the main conversation or of another sub-agent is refused as an unknown task and runs on. The result of a command that a message moved names TaskStop. Verify: a test per case in both Clients.
- [ ] AC4 Given TaskStop of a sub-agent from the main conversation, then its row reads `stopped` at once, and the Model is told once as recorded. Verify: a test compares taskstop-x-run-1, in place of the difference that the ledger names.
- [ ] AC5 Given a background sub-agent that is stopped with TaskStop, `x`, Ctrl+C or the stop chord while its background command runs a child program, then that whole process tree ends. Verify: a test on Windows that looks for the child's process after each kind of stop.
- [ ] AC6 Given a command and a sub-agent whose ends wait to be told, when the stop chord stops the others, then both ends reach the next request. Given a sub-agent that ended and that another agent's message resumes before its first result was told, then both results are told. Verify: a test per case.
- [ ] AC7 Given a person's No to a call of a sub-agent, then the sub-agent reads that the person refused it, that it must not reach the same result in another way, and that it goes on with what does not need it or says what it left undone (ADR 0025). Verify: a test reads the facts in the next request and that the words `Try another way` are gone.
- [ ] AC8 The ledger rows of R7, R8, R19 and R29 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out. The process trees are looked at on Windows.

## Edge cases to pin

- A command that starts with `sleep` still never moves.
- A sub-agent that names itself in TaskStop: refused.
- A permission rule for TaskStop holds for a sub-agent too.
- What the Model is told of a foreground sub-agent that was stopped while it worked follows the rule of f05-turns-and-streaming/13: the call had started, so it may have run in part, and it is not told as a call that never ran.

## Scope

Owns: subagents/stops.
Touches shared: TaskStop and the messages between agents.
Out of scope: TaskStop of one workflow agent (129) and of an observer (106); resuming a stopped sub-agent (102).

## Open questions

None.
