---
id: f12-background-and-delegated-work/77
type: story
title: "Give a sub-agent the tools of its servers"
status: ready-for-agent
blocked_by: [76]
covers: [R14]
areas: [agent-definition-servers]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 77: Give a sub-agent the tools of its servers

## Outcome

A sub-agent can call the tool servers its definition names. Demo path: `ryuzi -p "Do the work." --agents agents.json` with a type whose `mcpServers` holds a stdio server, and see the server's tool in the sub-agent's request and its answer to a call.

## Why

Ryuzi drops `mcpServers` without a word, and offers no sub-agent a server tool at all. The reference starts the server and offers its tool beside the declared ones, as recorded. Spec: f12-background-and-delegated-work R14.

## Interfaces

Consumes (exists at this ticket's base):
- The launch of a definition with its members: `a definition's permissionMode and skills apply to its sub-agent` (from 76).
- The Session's MCP Client (exists already).
Produces (exact, because later tickets and the ledger build on it):
- `a sub-agent is offered the tools of its definition's servers`

## Acceptance criteria

- [ ] AC1 What the present recording leaves out is recorded in print mode: a call of the inline server's tool, a definition that names a server of the Session, a `general-purpose` sub-agent in a Session with a server, a server that fails to start, and the server's process after the sub-agent ended. Verify: a new recording `agent-mcp-servers-print.json` in `tests/fixtures/background/`.
- [ ] AC2 A type with an inline stdio server is offered `mcp__<server>__<tool>` after its declared tools, as case `m2-mcpServers` of `agent-options-print.json` records, and a call reaches the server. Verify: a test in `apps/cli/tests/tool_loop/agent_options.rs`.
- [ ] AC3 A named server, a sub-agent of a type without a tools list and a server that fails behave as AC1 recorded. Verify: one test each in `agent_options.rs`.
- [ ] AC4 An inline server needs the same trust as a server the Session is given. A call goes through the Session's permission rules. The server's process ends as AC1 recorded. Verify: a test that finds no server process left at the end, and a deny rule that stops the call.
- [ ] AC5 The ledger row of R14 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The print Client against the offline Provider and a local stdio server of the test suite.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-definition-servers.
Touches shared: the Agent launch code and the MCP Client.
Out of scope: moving a sub-agent's call to the background; servers of agent files (F10); the coordinator's worker list, unless AC1 shows that it changes.

## Hints (may be stale)

- The function to change most is the launch in `crates/ryuzi-engine/src/application/tools/agent.rs` where the child's `mcp_tools` are cleared (two places; `agent/observers.rs` has a third).
- The Session's Client is in `crates/ryuzi-engine/src/adapters/output/mcp.rs`.

## Open questions

None.
