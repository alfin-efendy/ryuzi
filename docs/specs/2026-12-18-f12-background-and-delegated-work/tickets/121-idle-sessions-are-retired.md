---
id: f12-background-and-delegated-work/121
type: story
title: "An idle background Session gives its process back and wakes on demand"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [service/retirement]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 121: An idle background Session gives its process back and wakes on demand

## Outcome

A background Session that has finished keeps its process for an hour, or for up to four while the agent view is open. Then the process ends, and opening the Session or replying to it starts it again. Demo path: finish a background Session, set its time back past the limit, and see `ryuzi agents --json --all` list it without a pid.

## Why

Ryuzi's service keeps every background Session's process until `stop` or `rm`, so idle ones use memory for good. The source of 2.1.337 looks every minute and ends the process of a Session that has settled, has no Client attached, got no input lately and is not pinned, after one hour, and after one minute when memory is low (chunk-ff125bag.js, `lt=3600000`, `Ue=60000`; chunk-dmyq58fg.js, `retireIfSettled`). 2.1.341 changes it: "while it's open, agents that have finished usually stay ready for up to 4 hours instead of one". Spec: f12-background-and-delegated-work R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with the profile's job times set back, when a finished Session is 50 and 70 minutes old without an open view, and 70 minutes and 5 hours with one, when one waits for an answer, one is pinned and one runs a background command, then the job, the listing, the service's log and what a later attach shows are recorded. Verify: the new fixture tests/fixtures/background/idle-retirement.json exists and names 2.1.358. Where the harness cannot move the service's clock, the fixture says so and the numbers of the source and the changelog count.
- [ ] AC2 Given a background Session that finished an hour ago, when no Client is attached and no agent view is open, then its process ends, its job and conversation stay, and `agents --json --all` lists it in its last state without a pid. Given an open agent view, then the limit is four hours. Verify: tests on a controlled clock on both sides of both limits.
- [ ] AC3 Given a Session that works, asks something, runs a background command or a sub-agent, has a job or a wake-up pending, is pinned, has a Client attached or got input within the limit, then it keeps its process. Verify: a test per reason.
- [ ] AC4 Given a retired Session, when it is attached, opened from the view, replied to or named in `--bg --resume`, then it wakes with its conversation, worktree, mode, Model and effort, and no request goes out by itself. `logs` answers as recorded. Verify: a test per way.
- [ ] AC5 Given low memory as the system reports it, then a finished Session is retired after one minute. Verify: a test with a given memory state.
- [ ] AC6 Given the last process of the profile's Sessions, when it is retired, then the service exits as after a `stop` and the next use starts it again. Verify: a test reads the service's log.
- [ ] AC7 The ledger row of R40 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes. The service's clock and the memory state are given to it in its tests.

## Edge cases to pin

- A computer that slept: the time asleep does not count (the source shifts its clocks forward).
- A wake that arrives while the process is ending: the Session starts once.
- A service that was restarted counts from the job's times.

## Scope

Owns: service/retirement.
Touches shared: the service in `crates/ryuzi-engine/src/adapters/output/daemon/windows.rs`.
Out of scope: a spare Session kept ready, which Ryuzi does not have; pinning itself (114); what an opened Session shows while it starts (116).

## Open questions

None.
