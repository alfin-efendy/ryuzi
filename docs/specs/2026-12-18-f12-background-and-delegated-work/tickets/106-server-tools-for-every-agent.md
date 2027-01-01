---
id: f12-background-and-delegated-work/106
type: story
title: "Workflow agents, observers and teammates have the tools of the tool servers"
status: ready-for-agent
blocked_by: []
covers: [R14, R64]
areas: [agents/server-tools]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 106: Workflow agents, observers and teammates have the tools of the tool servers

## Outcome

An agent of a workflow, an observer and a teammate can call the tools of the Session's servers, as a sub-agent can. Demo path: run a workflow whose agent is asked to call a tool of a stdio server and read the call at the server.

## Why

Ryuzi gives these three no server's tools and does not say so, where the reference gives them (chunk-4zpg8dzx.js, `rW`). A sub-agent has them since ticket 77. Three parts of an observer are missing as well: the `skills` of its type, a line typed into its view (`tests/fixtures/background/observer-120x40.json`, main-row; `tests/fixtures/background/observer-review-120x40.json`, view-rest and view-running) and TaskStop of one observer. Spec: f12-background-and-delegated-work R14, R64.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with one stdio server in the Session and one in an agent type, when a workflow's agent, an observer and a teammate of that type search for a tool of each and call it, then their offers, the calls at the servers and the results are recorded, and with them a type that lists a server's tool, one that disallows it and a deny rule of the Session. Verify: the new fixtures tests/fixtures/background/server-tools-agents-print.json and tests/fixtures/background/server-tools-teammate-120x40.json exist and name 2.1.358.
- [ ] AC2 Given a workflow's agent, then it has the tools of the Session's servers and of its definition's own, behind ToolSearch as a sub-agent has them, less those its type or a rule leaves out. Verify: a test per case compares the fixture.
- [ ] AC3 Given an observer and a teammate, then the same holds, as far as the recording gives it to them. Verify: a test per case compares the fixtures.
- [ ] AC4 Given a server that a definition brings, then it starts with the agent, serves those of the type that run at once, and its process is gone once the last of them ended or was stopped. Verify: a test counts the server's processes.
- [ ] AC5 Given an observer whose type names `skills`, then they are in its conversation where the source puts them, after the first digest (chunk-1rt1r4f8.js). Verify: a test reads the observer's second request.
- [ ] AC6 Given a line typed in an observer's view, then the observer goes on with it as recorded, and its end is told. Given TaskStop with an observer's ID, then that observer alone ends. Verify: tests compare view-rest and view-running, and one counts the observers after the stop.
- [ ] AC7 The ledger rows of R14 and R64 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS1 and AS3 of the root spec: the executable in print mode with a fresh profile, its stream and the requests to the mock Provider. The teammate and the view are observed at AS2. The servers are the controlled peers of the existing tests.

## Edge cases to pin

- A server that is not connected yet when the agent starts.
- A Session in plan mode: only a tool that the server calls read-only runs by an allow rule (R14).
- A permission question of such an agent names the server's tool, and no answer means no call.

## Scope

Owns: agents/server-tools.
Touches shared: the connections to tool servers (F11) and the offer of a sub-agent.
Out of scope: hooks of a definition (f10-extensions-and-hooks/15); more members of a definition (f10-extensions-and-hooks/43); the record of a server that `--strict-mcp-config` skips (F01).

## Open questions

None.
