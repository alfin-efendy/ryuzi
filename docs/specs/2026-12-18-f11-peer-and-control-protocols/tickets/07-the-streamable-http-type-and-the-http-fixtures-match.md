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

A server entry may have the type `streamable-http` as an alias of `http`, in `--mcp-config`, in every saved scope and in a plugin: the server is read as an `http` server and spoken to as one. Demo path: run a print turn with a `streamable-http` entry and read its tool call in the peer's log.

## Why

The `streamable-http` type is not accepted from `--mcp-config`, and an entry of that type in the user, project or local scope or in a plugin is left out without a word (`file_config` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`). The reference's schema reads `type` as `http` or `streamable-http` and turns both into `http` (`chunk-w5hzhzjk.js`, `type:B(["http","streamable-http"]).transform(()=>"http")`). The other parts of R7 (sessions, event-stream answers, the replay after an expired session, 403, 404, 500 and malformed answers) are built and compared by the tests named in the ledger row of R7, among them `apps/cli/tests/mcp_http.rs::mcp_http_stateless_tool_print`, which compares `tests/fixtures/protocols/mcp-http-stateless-tool-print.json`. Spec: f11-peer-and-control-protocols R7.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others) (from 03).
- The `http` client with its fixtures and tests in `apps/cli/tests/mcp_http.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a `--mcp-config` entry of type `streamable-http` with a `url`, when a print run starts, then the server starts and appears in `system/init` as a connected server, and its tool can be called. Verify: a test at AS5 with the controlled peer in Streamable HTTP mode.
- [ ] AC2 Given two runs that differ only in the entry's `type`, `streamable-http` in one and `http` in the other, then the peer's request log (methods, paths, headers and bodies) is the same for both. Verify: a test at AS5 runs both and compares the two logs.
- [ ] AC3 The ledger row of R7 in `ledger.md` names the new tests as proof, and its gap loses the type name. What is left of the gap is ticket 50's. When nothing is left of the gap, the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC4 Given a `streamable-http` entry in the user scope, the local scope, an approved `.mcp.json` and a plugin's `mcpServers`, when a print run and the shell start, then each server starts and is listed as the same entry with the type `http` is. Verify: a test at AS5 with one server for each source, and a test at AS2 that reads `/mcp`.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. The existing `mcp_http.rs` tests, among them `mcp_http_stateless_tool_print`, guard the rest of R7 and are not edited; `cargo test --test mcp_http` still passes.

## Scope

Owns: mcp/http-transport.
Touches shared: none.
Out of scope: headers (the ticket of R10), proxies (R11) and timeouts (R12).

## Hints (may be stale)

- The entry is read in `Config::parse` of `crates/ryuzi-engine/src/adapters/output/mcp.rs`, which sends only `http` and `sse` to the HTTP client. The saved scopes already count `streamable-http` as a declaration (`declares` in the same file).

## Open questions

None.
