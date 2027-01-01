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

Ryuzi speaks to a server of type `sse` as the reference does in the cases the first recording leaves out: an `endpoint` event that never comes or names another origin, a stream that ends while a call is open, and the headers of the entry. Demo path: run a print turn against the peer in SSE mode, once with the stream ended by the peer during the call, and read the call's result and the server's state.

## Why

The client for `GET /sse`, the `endpoint` event and `POST` exists and is compared with `tests/fixtures/protocols/mcp-sse-legacy-print.json` by `apps/cli/tests/mcp_http.rs::mcp_sse_legacy_print`. That fixture does not cover an endpoint event naming an absolute URL or another origin, a stream that ends while a call is open, or reconnection of the stream, and no test covers an `endpoint` event that never comes. Ryuzi also refuses `headers` on an `sse` entry, which the reference's schema allows. Spec: f11-peer-and-control-protocols R8.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others) (from 03).
- The legacy client in `crates/ryuzi-engine/src/adapters/output/mcp/http.rs` (`open_legacy`) and the peer's legacy mode with its faults, `expire` among them (`tools/mcp-peer/README.md`) (existing).
Produces:
- The `headers` of an `sse` entry, sent on `GET /sse` and on each `POST`, with `${VAR}` and `${VAR:-default}` expanded. The ticket of R10 adds the helper's headers to the same place.
- An option of `tools/mcp-peer` that withholds the `endpoint` event, documented in its README.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for an `sse` server is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: (a) the `endpoint` event never comes; (b) the `endpoint` event names an absolute URL on the same origin, and one on another origin; (c) the stream ends while a call is open, and the next call after it; (d) an entry with `headers` and with `${VAR}` and `${VAR:-default}` in its `url` and `headers`. The recordings use the controlled peer with the option of this ticket. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an `sse` server that never sends the `endpoint` event, then the server is shown as the recording of (a) shows, and the run goes on without its tools. Verify: a test at AS5 with the controlled peer compares the fixture.
- [ ] AC3 Given an `endpoint` event with an absolute URL, then the client posts where the recording of (b) shows. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the stream ends while a call is open, then the call's result and the server's state equal the recording of (c). Verify: a test at AS5 compares the fixture, with the peer's `expire` fault for the end of the stream.
- [ ] AC5 Given an `sse` entry with `headers`, then they are sent on `GET /sse` and on each `POST` as the recording of (d) shows, with `${VAR}` and `${VAR:-default}` expanded as there. Verify: a test at AS5 compares the fixture.
- [ ] AC6 The ledger row of R8 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. `mcp_sse_legacy_print` guards the first recording and is not edited.

## Scope

Owns: mcp/sse-transport.
Touches shared: `tools/mcp-peer` (one option and its README row).
Out of scope: proxies for SSE (the ticket of R11), `headersHelper` (the ticket of R10), the legacy fallback from an `http` entry and the reconnection of the stream beyond what the recording of (c) shows.

## Open questions

None.
