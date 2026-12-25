---
id: f12-background-and-delegated-work/82
type: story
title: "Move any server's slow call and send the next one at once"
status: ready-for-agent
blocked_by: [62]
covers: [R36]
areas: [mcp-call-move]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 82: Move any server's slow call and send the next one at once

## Outcome

A slow call to an HTTP server moves to the background like one to a stdio server, and a moved call no longer holds up the next call to its server. Demo path: call a slow tool of an HTTP server in the shell, see it move, and call a quick tool of the same server while the first one runs.

## Why

Ryuzi moves the calls of stdio servers alone. A second call to the same stdio server waits until the moved one is answered, so a call that is never answered holds the Turn. Spec: f12-background-and-delegated-work R36.

## Interfaces

Consumes (exists at this ticket's base):
- The move of a slow MCP call in print mode and in the shell (from 62).
Produces (exact, because later tickets and the ledger build on it):
- `a moved call blocks no other call to its server`

## Acceptance criteria

- [ ] AC1 The reference is recorded: a slow call to a local HTTP server in the shell and in print mode, and a quick call to the same stdio server while a moved call is never answered, from the main conversation and from a sub-agent. Verify: new recordings `mcp-move-servers-120x40.json` and `mcp-move-servers-print.json` in `tests/fixtures/background/`.
- [ ] AC2 An HTTP server's slow call moves after the same delay and under the same switches as a stdio server's, and its answer starts a notification Turn. Verify: tests in `apps/cli/tests/print/mcp_tasks.rs` and `apps/cli/src/adapters/input/tui/tests/mcp_move.rs`.
- [ ] AC3 A second call to a server is sent while an earlier one waits, and each answer reaches its own call, also in reverse order. Verify: a unit test of the MCP Client, and a test in `mcp_tasks.rs` where the first call is never answered.
- [ ] AC4 Stopping one call cancels that call alone, and a server's end fails every call that waits for it. Verify: unit tests beside the MCP Client.
- [ ] AC5 The ledger row of R36 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The MCP Client's unit seam with local servers, and both Clients against the offline Provider.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: mcp-call-move.
Touches shared: the MCP Client's transports.
Out of scope: Ctrl+B on a waiting call (F02); a server's question to the person (f11-peer-and-control-protocols/13); a moved call in a resumed Session; the record shapes (F01).

## Hints (may be stale)

- The functions to change most are `start_call` and `start_apart` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`; `Client::is_stdio` is the gate.
- Source: chunk-t1jddts1.js gives a delay to every server type but `sse-ide`, `ws-ide` and an `sdk` server that opts out.

## Open questions

None.
