---
id: f11-peer-and-control-protocols/11
type: story
title: "MCP HTTP and SSE connections follow the proxy variables"
status: ready-for-agent
blocked_by: [08]
covers: [R11]
areas: [mcp/proxy]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: MCP HTTP and SSE connections follow the proxy variables

## Outcome

The HTTP and SSE clients follow `HTTP_PROXY` and `NO_PROXY`, and handle a proxy's 403 to `CONNECT` and a 407 as recorded. Demo path: run a print turn with `HTTP_PROXY` set to the loopback proxy of the fixtures and read the proxy's log.

## Why

The MCP HTTP client follows no proxy variable. Spec: f11-peer-and-control-protocols R11.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 08, as its Outcome states it.
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `HTTP_PROXY` and a server URL, then the request goes through the proxy, and a host in `NO_PROXY` does not, as `fixtures/protocols/mcp-http-proxy-print.json` records. Verify: a test at AS5 compares the fixture.
- [ ] AC2 Given a proxy that answers 403 to `CONNECT`, then the server is shown as failed as `fixtures/protocols/mcp-https-connect-403-print.json` records. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a proxy that answers 407, then the connection ends as `fixtures/protocols/mcp-http-proxy-407-print.json` records. Verify: a test at AS5 compares the fixture.
- [ ] AC4 The ledger row of R11 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. Proxies run on loopback addresses only.

## Scope

Owns: mcp/proxy.
Touches shared: none.
Out of scope: the proxy settings of the Provider (F04).

## Open questions

None.
