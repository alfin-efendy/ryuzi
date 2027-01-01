---
id: f12-background-and-delegated-work/129
type: story
title: "A workflow rides out a throttled reply, and one of its agents can be stopped alone"
status: ready-for-agent
blocked_by: []
covers: [R66]
areas: [workflow/agent-limits]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 129: A workflow rides out a throttled reply, and one of its agents can be stopped alone

## Outcome

An agent of a workflow whose reply was throttled tries again after a pause, TaskStop ends one agent without the run, and agents with a shared beginning use the Provider's cache. Demo path: ask the Model to stop one agent of a running workflow by its ID and see the run go on.

## Why

These parts of R66 are read from the source of 2.1.337 and not built. Spec: f12-background-and-delegated-work R66.

- A reply without a stop reason, with fewer than 50 output tokens, after a long wait counts as throttled: the run's log says `[<label>] throttled response (no stop_reason, <n> output tokens in <s>s) — sleeping 45s before retry`, and the agent runs once more as `<label> (throttle-retry)` (chunk-dy1shxyf.js).
- TaskStop with the ID of a running workflow agent stops it alone: it `is being stopped. Workflow <id> keeps running, and its script gets null for this agent.` (chunk-g4xd0wj3.js). The refusal of an unknown ID lists the running agents.
- A shared head (`sharedHeadLength`) is sent as a block of its own that is cached. Ryuzi sends one block.
- 2.1.348: "Fixed some workflows failing immediately with the error "parallel() expects an array of functions, not promises"". Ryuzi refuses an array of promises in the same way (`crates/ryuzi-engine/src/application/workflow/globals.js`). Which scripts run now is not said, so it is measured.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in print mode under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a workflow calls `parallel()` with functions, with the promises of `agent()` calls, with both and with values, when an agent's reply ends without a stop reason after the recorded time, when TaskStop names a running agent and an unknown one, and when two agents share a head, then the results, the log lines and the requests are recorded. Verify: the new fixture tests/fixtures/background/workflow-agent-limits-358-print.json exists and names 2.1.358.
- [ ] AC2 Given each form of `parallel()` in the fixture, then the script runs or fails as recorded. Its calls start once, and the replay keys of a resumed run stay the same. Verify: a test per form compares the results and the journal.
- [ ] AC3 Given a throttled reply, then the agent waits 45 s and runs once more under the recorded label, the log has the recorded line, and a second throttled reply ends the tries with its line. Stopping the run ends the wait. Verify: a test on a controlled clock.
- [ ] AC4 Given TaskStop with the ID of a running workflow agent, then that agent ends, its call gives `null`, the run goes on and its end counts the agent as recorded. The refusal of an unknown ID lists the running ones. Verify: a test compares the fixture.
- [ ] AC5 Given agents with a shared head on a Provider with prompt caching, then the head is a block of its own with the recorded cache marker. On another Provider, or with prompt caching off (f07-context-and-memory/19), the text is sent as before and no agent is held back for the cache. Verify: a test compares the request bodies.
- [ ] AC6 The ledger row of R66 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 and AS3 of the root spec: the executable in print mode with a fresh profile, its stream and the requests to the mock Provider.

## Edge cases to pin

- TaskStop of an agent that waits for a slot.
- A throttled reply of an agent with a schema.
- An agent that ends while TaskStop is on its way.

## Scope

Owns: workflow/agent-limits.
Touches shared: `crates/ryuzi-engine/src/application/tools/workflow/agents.rs`.
Out of scope: the wait at a used-up account (ADR 0101); the default stall time (101); a token target for a run, which nothing gives one yet.

## Open questions

None.
