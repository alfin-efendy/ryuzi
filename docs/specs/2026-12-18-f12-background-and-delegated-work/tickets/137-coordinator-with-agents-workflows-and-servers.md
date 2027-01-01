---
id: f12-background-and-delegated-work/137
type: story
title: "Coordinator mode works with an agent, a workflow and tool servers"
status: ready-for-agent
blocked_by: []
covers: [R65]
areas: [coordinator/combinations]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 137: Coordinator mode works with an agent, a workflow and tool servers

## Outcome

A Session in coordinator mode tells its Model which tools its workers have, the tool servers included, and goes together with `--agent`, a workflow and a message to a finished worker as the reference does. Demo path: run `RYUZI_COORDINATOR_MODE=1 ryuzi -p "hi"` with a tool server and read the reminder on workers in the request.

## Why

`tests/fixtures/background/coordinator-print.json` says what it leaves out: "a Workflow run by the coordinator, --agent with coordinator mode, SendMessage to a finished worker". Two more points are wrong in Ryuzi. Spec: f12-background-and-delegated-work R65.

- The reminder that tells the coordinator what a worker can use names no tool server, though a worker has the tools of the Session's servers since ticket 77. The strings of 2.1.358 hold `Workers have access to MCP tools from these connected MCP servers:`.
- The list of tools in that reminder is fixed, so it also names a tool that the Session's rules take away.

## Interfaces

Consumes (exists at this ticket's base):
- Coordinator mode (`enter_coordinator` in `crates/ryuzi-engine/src/application/tools/agent.rs`), workers, workflows, and a message to an ended sub-agent (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in print mode with `CLAUDE_CODE_COORDINATOR_MODE=1` under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the run has a connected tool server and one that fails to connect, when a deny rule takes Bash away, when `--agent` names a definition with its own tools and Model, when the coordinator starts a workflow with one agent, when it sends a message to a worker that has finished, when it calls Monitor and a tool of the server itself, and when it loads a read-only skill without a rule and under an ask rule for `Skill`, then the requests, the calls and the records are recorded. Verify: the new fixture tests/fixtures/background/coordinator-combinations-print.json exists and names 2.1.358.
- [ ] AC2 Given tool servers, then the reminder names those that are connected, in the recorded form and place, and changes when a server comes or goes as recorded. Given a tool that a rule takes away, then the reminder names it or not, as recorded. Its other words are Ryuzi's own (ADR 0025). Verify: a test compares the names and the place.
- [ ] AC3 Given `--agent` beside the mode, then the tools, the instructions and the Model of the coordinator and of its workers are the recorded ones. Verify: a test compares the requests.
- [ ] AC4 Given a workflow that the coordinator starts, and a message to a finished worker, then each runs or is refused as recorded, and the coordinator hears of the end once. A tool that is no coordinator's, and a skill under a rule, are answered as recorded, where Ryuzi follows the source today. Verify: a test per case.
- [ ] AC5 The ledger row of R65 names the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. A remote workspace stays in the gap as a part of the server and web-app phase (product-parity/D5), because nothing starts one locally. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS3 of the root spec: print runs against the mock Provider and a controlled tool server.

## Edge cases to pin

- A server that connects after the first request.
- `RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL` with a definition that names a Model: the recording of ticket 29 holds.

## Scope

Owns: coordinator/combinations.
Touches shared: the reminders of the first message.
Out of scope: skills and commands that a person types in print mode (F10), `--bare` itself (F01), and the terminal, which has no coordinator mode locally.

## Open questions

None.
