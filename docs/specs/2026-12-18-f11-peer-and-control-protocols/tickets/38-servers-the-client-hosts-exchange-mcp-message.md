---
id: f11-peer-and-control-protocols/38
type: story
title: "Servers the client hosts exchange mcp_message"
status: ready-for-agent
blocked_by: [32]
covers: [R47]
areas: [control/sdk-servers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: Servers the client hosts exchange mcp_message

## Outcome

A server that the client hosts in its own process (`sdk` type) exchanges MCP messages through `mcp_message`, and `mcp_set_servers` replaces the set during the run. Demo path: register an `sdk` server at `initialize` and call one of its tools.

## Why

Nothing records an `sdk` server or `mcp_message`. Spec: f11-peer-and-control-protocols R47.

## Interfaces

Consumes (exists at this ticket's base):
- The client state registered by `initialize` in ticket 32 (hooks, SDK servers, agents, output schema).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for an `sdk` server at `initialize`, `mcp_message` in both directions and `mcp_set_servers` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an `sdk` server, then its tools are offered and a call goes out as `mcp_message` and returns, as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `mcp_set_servers`, then the set is replaced during the run as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R47 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/sdk-servers.
Touches shared: none.
Out of scope: servers of the other transports (the tickets of R6 to R9).

## Open questions

None.
