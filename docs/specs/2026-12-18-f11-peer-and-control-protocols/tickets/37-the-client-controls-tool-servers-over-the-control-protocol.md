---
id: f11-peer-and-control-protocols/37
type: story
title: "The client controls tool servers over the control protocol"
status: ready-for-agent
blocked_by: [02]
covers: [R46]
areas: [control/mcp]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: The client controls tool servers over the control protocol

## Outcome

The client reads the servers' state, reconnects, turns them on or off, calls a tool, reads a resource and runs or clears a server's sign-in over the control protocol. Demo path: write `mcp_status` and read the reply.

## Why

Nothing records the MCP control requests. Spec: f11-peer-and-control-protocols R46.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp_status`, reconnect, toggle, tool call, resource read and sign-in requests is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `mcp_status`, then the reply lists each server with its state as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given the reconnect, toggle, tool call and resource requests, then each acts and replies as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the sign-in requests, then they run or clear a server's sign-in as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC5 The ledger row of R46 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it. Servers come from `tools/mcp-peer`.

## Scope

Owns: control/mcp.
Touches shared: none.
Out of scope: the sign-in flow itself (the tickets of R22) and the `/mcp` panel (R21).

## Open questions

None.
