---
id: f11-peer-and-control-protocols/09
type: story
title: "A WebSocket server is spoken to"
status: ready-for-agent
blocked_by: [03]
covers: [R9]
areas: [mcp/ws-transport]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: A WebSocket server is spoken to

## Outcome

Ryuzi connects to a server of type `ws` over one socket, lists its tools and calls them. Demo path: run a print turn against the peer in WebSocket mode and read the tool call.

## Why

Nothing records a WebSocket server, and Ryuzi has no WebSocket client. Spec: f11-peer-and-control-protocols R9.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a `ws` server: the handshake, headers, a tool list and a call, and a closed socket is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an entry of type `ws`, when a print run starts, then the client speaks to it as recorded, over one socket. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given the socket closes during a call, then the call and the server end as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC4 The ledger row of R9 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/ws-transport.
Touches shared: none.
Out of scope: proxies (the ticket of R11).

## Open questions

None.
