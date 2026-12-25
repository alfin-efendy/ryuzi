---
id: f02-terminal-interaction/137
type: task
title: "MCP and web fetch sends stop at a timeout"
status: ready-for-agent
blocked_by: []
covers: []
areas: [engine/http-sends]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 137: MCP and web fetch sends stop at a timeout

## Outcome

A request to an MCP server or a web page is sent whole or fails with an error. It no longer goes on over a connection whose state is unknown. What a person sees in the normal case stays the same.

## Why

Both connections send with a timeout of 100 ms and try again after each timeout. Winsock leaves a socket in an unknown state after a send timed out, so a large request can arrive damaged. The same pattern on the receiving side failed with os error 997 on 2026-12-22 and was replaced. No damaged request was seen. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction has no requirement for it. The connections serve f11-peer-and-control-protocols and f08-actions-and-tools.

## Interfaces

Consumes:
- `ReceivingSocket`, `TimedSocket`, `PageSocket` and `PageClock` in `crates/ryuzi-engine/src/adapters/output/http.rs` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 After a send on `TimedSocket` or `PageSocket` timed out, nothing more is sent on that connection. The connection is closed, and the request fails with the error it has today for its deadline. Verify: a search finds no loop that sends again after a timeout, and a test with a peer that stops reading gets one error.
- [ ] AC2 A slow peer reads a body of 8 MiB in small steps over several seconds. Within the deadline it receives every byte once and in order. Verify: a loopback test for each socket compares the length and the bytes of the received body.
- [ ] AC3 An interruption and a deadline each end a blocked send within one second. Verify: a loopback test for each with a peer that never reads.
- [ ] AC4 The silence limit ends a send that makes no progress, as it does today. Verify: a loopback test with a peer that pauses for longer than the limit, and one that pauses for less.
- [ ] AC5 The bytes on the wire and the receive side do not change. Verify: the existing tests of `http.rs` and the test target `mcp_http` pass unchanged.
- [ ] AC6 This ticket changes no terminal test target. `terminal_mcp`, `terminal_web_fetch`, `terminal_web_search` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.

## Test seam

Unit tests with loopback sockets in `http.rs`, beside those of the receive side. Nothing is recorded, because the wire does not change.

## Scope

Owns: engine/http-sends.
Changes most: `write` of `TimedSocket` and of `PageSocket` in `http.rs`.
Out of scope: the sends of a Provider request, the TLS settings, and the callback listener in `loopback.rs`.

## Hints (may be stale)

`PAGE_POLL` is 100 ms, and `PageClock::io` holds the loop. The receive side blocks on a thread of its own and is waited for in steps. A send can be built the same way, or a watcher can shut the socket down at the deadline or the interruption, as long as AC3 holds on Windows. Add no crate.

## Open questions

None.
