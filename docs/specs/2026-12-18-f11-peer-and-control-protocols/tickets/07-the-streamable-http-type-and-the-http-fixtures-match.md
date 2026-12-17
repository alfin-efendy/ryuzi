---
id: f11-peer-and-control-protocols/07
type: story
title: "The streamable-http type and the HTTP fixtures match"
status: ready-for-agent
blocked_by: [03]
covers: [R7]
areas: [mcp/http-transport]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The streamable-http type and the HTTP fixtures match

## Outcome

`--mcp-config` accepts the `streamable-http` type as an alias of `http`, and the stateless-tool fixture is compared by a test. Demo path: run a print turn with a `streamable-http` entry and read its tool call in the peer's log.

## Why

The `streamable-http` type is not accepted from `--mcp-config`, and `tests/fixtures/protocols/mcp-http-stateless-tool-print.json` is compared by no test. Spec: f11-peer-and-control-protocols R7.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a `--mcp-config` entry of type `streamable-http`, then it is read as `http` and the server is spoken to as an HTTP server. Verify: a test at AS5 with the controlled peer.
- [ ] AC2 Given the fixture `tests/fixtures/protocols/mcp-http-stateless-tool-print.json`, then the requests and records equal it. Verify: a test at AS5 compares the fixture.
- [ ] AC3 The ledger row of R7 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/http-transport.
Touches shared: none.
Out of scope: headers (the ticket of R10), proxies (R11) and timeouts (R12).

## Open questions

None.
