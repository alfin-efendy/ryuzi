---
id: f11-peer-and-control-protocols/08
type: story
title: "A legacy SSE server is spoken to"
status: ready-for-agent
blocked_by: [03]
covers: [R8]
areas: [mcp/sse-transport]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: A legacy SSE server is spoken to

## Outcome

Ryuzi connects to a server of type `sse`: `GET /sse`, the `endpoint` event, and requests by `POST`. Demo path: run a print turn against the peer in SSE mode and read the tool call.

## Why

Ryuzi has no SSE client; only `mcp add --transport sse` writes such an entry. The fixture `tests/fixtures/protocols/mcp-sse-legacy-print.json` records the reference. Spec: f11-peer-and-control-protocols R8.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others).
- The code and tests of the executable as they stand (existing).
Produces:
- The SSE client: a server of type `sse` connected by `GET /sse`, the `endpoint` event and requests by `POST`, in the place where the other transports are chosen.

## Acceptance criteria

- [ ] AC1 Given an entry of type `sse`, when a print run starts, then the client reads the `endpoint` event from `GET /sse` and posts its requests to that endpoint. Verify: a test at AS5 compares `tests/fixtures/protocols/mcp-sse-legacy-print.json`.
- [ ] AC2 Given the connection ends or the endpoint event is missing, then the server is shown as failed as the fixture records. Verify: a test at AS5 with the controlled peer.
- [ ] AC3 The ledger row of R8 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/sse-transport.
Touches shared: none.
Out of scope: proxies for SSE (the ticket of R11).

## Open questions

None.
