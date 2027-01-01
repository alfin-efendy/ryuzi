---
id: f12-background-and-delegated-work/105
type: story
title: "Teammates reach sub-agents, and their views show what waits"
status: ready-for-agent
blocked_by: []
covers: [R19, R37, R62]
areas: [teams/messages]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 105: Teammates reach sub-agents, and their views show what waits

## Outcome

A teammate can send a message to a sub-agent, the lead reads its team's mail between two steps of its Turn, and a teammate's view shows a typed line and a wait at once. A blocked task tells who claims it what it waits for. Demo path: type a line into the view of a teammate at work and see it there with `1 queued` in the footer.

## Why

These parts of R19 and R62 are recorded or read and not built, and the changelog adds one to R37. Spec: f12-background-and-delegated-work R19, R37, R62.

- 2.1.353: "Agent teams: Fixed `TaskUpdate` not warning when an agent claims a task that is still blocked". The output type of TaskUpdate in 2.1.358 has the member `openBlockers`, and the strings say of it: "With agent teams on, the IDs of unfinished tasks that block the task this call assigned or started". They also hold " is still blocked by ". Ryuzi's `crates/ryuzi-engine/src/application/tools/tasks.rs` has no such check.
- 2.1.352: "Fixed a stopped teammate still running its queued tool calls". Ryuzi looks for the stop before each call, so this is a test to add.
- Recorded and not built: the row that counts down a teammate's wait between two tries (`tests/fixtures/background/team-interrupt-120x40.json`, t-retry), a typed line that shows at once as `1 queued` (t-escape-typed), and a stopped teammate's background command that goes on and is told of when it is resumed (`tests/fixtures/background/team-lifecycle-120x40.json`, t-command-resumed).
- Read from the source: a teammate's send to a sub-agent, a workflow agent's to an ended one, a sub-agent named as `name [ref]` (chunk-xs97k5af.js `me`), and mail that reaches the lead between the steps of its running Turn.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with agent teams on, when a teammate sends to a sub-agent of the lead by name and by `name [ref]`, when mail arrives while the lead's Turn goes from one call to the next, and when a teammate sets a blocked task to `in_progress` and another is given it with `owner`, then the answers and requests are recorded. Verify: the new fixture tests/fixtures/background/team-messages-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a teammate's SendMessage to a sub-agent, and a workflow agent's to an ended one, then the message is delivered or resumes the recipient as one of the main conversation does, and `name [ref]` names the sub-agent that ListAgents lists with that ref. Verify: a test per sender compares the fixture.
- [ ] AC3 Given mail for the lead while its Turn runs, then the next request of that Turn carries it once, and no Turn is started for it afterwards. Verify: a test compares the fixture.
- [ ] AC4 Given a teammate that waits between two tries of a request, then its view counts the wait down as recorded. Given a line typed to one at work, then its view shows the line at once and its footer row reads `1 queued` until its Turn takes it. Verify: tests compare t-retry and t-escape-typed.
- [ ] AC5 Given a teammate that is stopped while its background command runs, then the command goes on, and the teammate is told of its end when a message starts it again. Leaving the Session ends the command. Verify: a test compares t-command-resumed.
- [ ] AC6 Given agent teams on and a task with an unfinished task in `blockedBy`, when TaskUpdate gives it an `owner` or sets it to `in_progress`, then the change is made, and the result says that the task is still blocked and by which, as recorded. With teams off the result is as today. Verify: a test compares the fixture.
- [ ] AC7 Given a reply of a teammate with three calls, when the teammate is stopped during the first, then the second and the third do not run. Verify: a test counts the calls.
- [ ] AC8 The ledger rows of R19, R37 and R62 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- A deny rule for the Agent tool also refuses the start of a teammate that left (source, chunk-nkgzbsyw.js).
- A sub-agent and a teammate of one name: the teammate's exact name goes first, as today.

## Scope

Owns: teams/messages.
Touches shared: the inbox of the main conversation and the sub-agent's view.
Out of scope: Monitor for a teammate, which stays the main conversation's (ADR 0092); plan approval (f08-actions-and-tools/14); the TeammateIdle hook (f10-extensions-and-hooks/13); panes.

## Open questions

None.
