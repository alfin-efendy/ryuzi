---
id: f12-background-and-delegated-work/136
type: story
title: "A Monitor's ends, stops and rows in the shell are the recorded ones"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [monitor/shell-ends]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 136: A Monitor's ends, stops and rows in the shell are the recorded ones

## Outcome

A Monitor that fails, runs out of time, is stopped, or runs while the person leaves behaves in the shell as the reference's does. Demo path: let a Monitor print two lines and fail, and compare its rows and the notice that the Model gets.

## Why

`tests/fixtures/background/bg-monitor-tty-120x40.json` records one watch that ends well. It leaves out "timeout expiry, a failing monitor, the ws WebSocket input, TaskStop on an existing task". The ledger names more that nobody measured: an event that was printed just before TaskStop, Esc during the Turn that starts the watch, several watches and other work at once, an event of several lines, and the exit with a watch that runs. Ryuzi follows the source there. Spec: f12-background-and-delegated-work R30.

The `ws` input stays refused in Ryuzi's own words. That is decided (D14, ADR 0070, ADR 0092) and not part of this ticket.

## Interfaces

Consumes (exists at this ticket's base):
- The Monitor tool in the shell and in print mode, its keeper, its rows and its place in the background list (existing, ADR 0070, ADR 0092).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in a terminal of 120x40 under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a Monitor (a) prints two lines and exits with 3; (b) reaches a `timeout_ms` of 3000 with a line waiting; (c) prints an event of three lines and one of 600 characters; (d) is stopped by TaskStop in the Turn after its start, 50 ms after it printed a line; (e) runs beside a second one, a background command and a sub-agent, which all end within one second; (f) was started in a Turn that Esc interrupts, while a sub-agent of an earlier Turn runs; (g) runs when the person presses Ctrl+C twice and types `/exit`, then the rows, the footer, the notices that the Model gets with their order and the requests are recorded. Verify: the new fixture tests/fixtures/background/monitor-ends-120x40.json exists and names 2.1.358.
- [ ] AC2 Given the cases (a), (b) and (c), then the rows, the notices and their states equal the recording. Verify: a test per case compares the fixture.
- [ ] AC3 Given case (d), then the line that came before the stop reaches the Model where the recording shows it and nowhere else, and the stop's answer and row are the recorded ones. Verify: a test compares the requests in order.
- [ ] AC4 Given case (e), then each end is told once, in the recorded number of Turns and in the recorded order. Verify: a test compares the notices.
- [ ] AC5 Given case (f), then the watch goes on or ends as recorded, and the sub-agent goes on. Verify: a test looks for the process.
- [ ] AC6 Given case (g), then the exit asks as recorded, and after the exit no program of the watch runs. Verify: a test looks for the processes by their parent.
- [ ] AC7 The ledger row of R30 names the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. The refused `ws` input stays named as a decided difference. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out. The cases need a shell, so they run outside the command sandbox, as the header says.

## Edge cases to pin

- A watch whose command ends in the same moment as its time: one end is told.
- On Windows a stopped watch also ends the programs that its command started. 2.1.352 repaired this in the reference, and Ryuzi ends the whole tree today. A guard.

## Scope

Owns: monitor/shell-ends.
Touches shared: the background list and the exit question.
Out of scope: the permission prompt of a Monitor (f08-actions-and-tools/24), the `ws` input, a sub-agent's Monitor (ADR 0092), and the screen-reader mode (F02).

## Open questions

None.
