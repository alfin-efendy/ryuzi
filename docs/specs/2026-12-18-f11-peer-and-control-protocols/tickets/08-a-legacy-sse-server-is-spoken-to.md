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

The client for `GET /sse`, the `endpoint` event and `POST` exists and is compared with `tests/fixtures/protocols/mcp-sse-legacy-print.json` by `apps/cli/tests/mcp_http.rs::mcp_sse_legacy_print`. That fixture does not cover an endpoint event naming an absolute URL or another origin, a stream that ends while a call is open, or reconnection of the stream, and no test covers an `endpoint` event that never comes. `sse-cut` in `tests/fixtures/background/mcp-move-trouble-print.json` records a stream that ends with two calls waiting and is opened again seconds later; Ryuzi fails the server for good there. Ryuzi also refuses `headers` on an `sse` entry, which the reference's schema allows. It starts an `sse` entry from `--mcp-config` alone: one in a saved scope, also one that `ryuzi mcp add --transport sse` just wrote, is left out without a word (`file_config` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`). Spec: f11-peer-and-control-protocols R8.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others) (from 03).
- The legacy client in `crates/ryuzi-engine/src/adapters/output/mcp/http.rs` (`open_legacy`) and the peer's legacy mode with its faults, `expire` among them (`tools/mcp-peer/README.md`) (existing).
Produces:
- The `headers` of an `sse` entry, sent on `GET /sse` and on each `POST`, with `${VAR}` and `${VAR:-default}` expanded. The ticket of R10 adds the helper's headers to the same place.
- An option of `tools/mcp-peer` that withholds the `endpoint` event, documented in its README.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for an `sse` server is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: (a) the `endpoint` event never comes; (b) the `endpoint` event names an absolute URL on the same origin, and one on another origin; (c) the stream ends while one call is open in the foreground, and the next call after it, which `sse-cut` does not hold; (d) an entry with `headers` and with `${VAR}` and `${VAR:-default}` in its `url` and `headers`. The recordings use the controlled peer with the option of this ticket. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an `sse` server that never sends the `endpoint` event, then the server is shown as the recording of (a) shows, and the run goes on without its tools. Verify: a test at AS5 with the controlled peer compares the fixture.
- [ ] AC3 Given an `endpoint` event with an absolute URL, then the client posts where the recording of (b) shows. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the stream ends while a call is open, then the calls' results, the stream that is opened again and the server's state equal the recording of (c) and `sse-cut`. Verify: a test at AS5 compares both fixtures, with the peer's `expire` fault for the end of the stream.
- [ ] AC5 Given an `sse` entry with `headers`, then they are sent on `GET /sse` and on each `POST` as the recording of (d) shows, with `${VAR}` and `${VAR:-default}` expanded as there. Verify: a test at AS5 compares the fixture.
- [ ] AC6 The ledger row of R8 in `ledger.md` names the new tests as proof, and its gap names only the sign-in after a 401 to a call, which ticket 57 starts. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given an `sse` entry in the user scope, the local scope, an approved `.mcp.json` and a plugin's `mcpServers`, when a print run and the shell start, then each server starts as an `http` entry there does, its tools can be called, and `/mcp` lists it. Verify: a test at AS5 with one server for each source, one of them written by `ryuzi mcp add --transport sse`, and a test at AS2.
- [ ] AC8 Given a 401, 403, 404 or 500 to one call while another waits on the stream, then the refused call fails alone, as `sse-refused`, `sse-refused-401`, `sse-refused-403` and `sse-refused-404` of `mcp-move-trouble-print.json` record. The text of the 401 case comes from a client registration, so it is compared once ticket 57 is done. Verify: `a_call_over_a_legacy_stream_fails_alone` and a test at AS5 for each status.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. `mcp_sse_legacy_print` guards the first recording and is not edited.

## Scope

Owns: mcp/sse-transport.
Touches shared: `tools/mcp-peer` (one option and its README row).
Out of scope: proxies for SSE (the ticket of R11), `headersHelper` (the ticket of R10), the sign-in after a 401 (20, 57), the legacy fallback from an `http` entry and the reconnection of the stream beyond what the two recordings show.

## Open questions

None.
