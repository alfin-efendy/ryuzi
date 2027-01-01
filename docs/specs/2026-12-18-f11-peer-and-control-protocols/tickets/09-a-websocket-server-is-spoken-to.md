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

Ryuzi connects to a server of type `ws` over one socket, at a `ws://` or a `wss://` address, lists its tools and calls them. Demo path: run a print turn against the peer in WebSocket mode and read the tool call.

## Why

Nothing records a WebSocket server, Ryuzi has no WebSocket client, and the controlled peer `tools/mcp-peer` has no WebSocket mode, so the reference cannot be recorded against it yet. Spec: f11-peer-and-control-protocols R9.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others) (from 03). Ticket 03 does not accept the type ws, so this ticket adds it with the ws fields of the reference's schema: `type`, `url`, `headers`, `headersHelper`, `timeout`, `alwaysLoad`, `bareElicitationCapability` and `role` (`chunk-w5hzhzjk.js`).
- The peer's `--listen` mode and its log (`tools/mcp-peer/README.md`) and the client of the other transports in `crates/ryuzi-engine/src/adapters/output/mcp/` (existing).
Produces:
- The `headers` of a `ws` entry, sent with the handshake. The ticket of R10 adds the helper's headers to the same place.
- A WebSocket mode of `tools/mcp-peer`: a path on the `--listen` address that upgrades to a WebSocket, answers the MCP requests the peer answers over stdio, and logs the handshake request with its headers in arrival order, each frame and the close. It is documented in the peer's README.

## Acceptance criteria

- [ ] AC1 Given the peer in WebSocket mode, then a test client that upgrades the connection gets the answers the peer gives over stdio, and the log holds the handshake, the frames and the close. Verify: the peer's own tests, `cargo test --locked --manifest-path tools/mcp-peer/Cargo.toml`.
- [ ] AC2 The reference's behaviour for a `ws` server is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, against the peer of AC1: the handshake request (method, target, headers in arrival order, subprotocol), the `initialize`, a tool list and a call, an entry with `headers`, the server closing the socket during a call and between calls, and a server that answers the upgrade with a status other than 101. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given an entry of type `ws` with a `ws://` URL on loopback, when a print run starts, then the client speaks to it as recorded, over one socket, with the header substitutions of ADR 0037 (no header named after another product, `User-Agent: ryuzi/<version>`), and the server appears in `system/init` as connected. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given an entry with `headers`, then they are sent with the handshake as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given the socket closes during a call, or between two calls, or the upgrade is answered with a status other than 101, then the call, the server's state and the next call end as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC6 The ledger row of R9 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given a `wss://` address, then the same exchange runs over TLS, under the certificate rules that the HTTP client of the MCP transports has for an `https` address, and a certificate that those rules refuse makes the server failed. No recording over TLS exists, because the harness uses plain sockets on loopback; the reference's schema takes any address (`chunk-w5hzhzjk.js`: "type:x("ws"),url:lt()"). Verify: a test beside the client with a loopback TLS server and the test certificate of `crates/ryuzi-engine/src/adapters/output/http.rs`, once trusted and once not.
- [ ] AC8 Given a `ws` entry in the user scope, the local scope, an approved `.mcp.json` and a plugin's `mcpServers`, when a print run and the shell start, then each server starts and `/mcp` lists it. Verify: a test at AS5 with one server for each source, and a test at AS2.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/ws-transport.
Touches shared: `tools/mcp-peer` (the WebSocket mode and its README rows); the entry reader of ticket 03 (one type name).
Out of scope: proxies (the ticket of R11) and `headersHelper` (R10).

## Open questions

None.
