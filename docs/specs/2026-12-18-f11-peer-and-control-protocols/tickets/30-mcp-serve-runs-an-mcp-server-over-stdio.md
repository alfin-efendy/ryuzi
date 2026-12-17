---
id: f11-peer-and-control-protocols/30
type: story
title: "mcp serve runs an MCP server over stdio"
status: ready-for-agent
blocked_by: []
covers: [R36]
areas: [mcp/serve-stdio]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: mcp serve runs an MCP server over stdio

## Outcome

`ryuzi mcp serve` answers `initialize`, lists the built-in tools and runs a tool call over stdio. Demo path: pipe an `initialize` and a `"tools/list"` request to `ryuzi mcp serve`.

## Why

Ryuzi has no MCP server. Spec: f11-peer-and-control-protocols R36, with ADR 0037.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- The stdio MCP server of `ryuzi mcp serve`: its `initialize` answer, its tool list and its tool-call handling.

## Acceptance criteria

- [ ] AC1 Given an `initialize` with protocol version `2025-11-25`, then the answer echoes that version and names Ryuzi, as `tests/fixtures/protocols/mcp-serve-stdio.json` records with the substitutions of ADR 0037. Verify: a test at AS5 with a second client compares the fixture.
- [ ] AC2 Given `"tools/list"`, then the built-in tools are offered as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a `"tools/call"`, then the tool runs and its result equals the recording. Verify: a test at AS5 compares the fixture.
- [ ] AC4 The hidden entry of `mcp serve` in `apps/cli/src/adapters/input/cli/hidden.rs` is replaced by the command. Verify: `ryuzi mcp serve` no longer prints `ryuzi: unsupported invocation`.
- [ ] AC5 The ledger row of R36 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. The second client drives `ryuzi mcp serve`.

## Scope

Owns: mcp/serve-stdio.
Touches shared: none.
Out of scope: HTTP and `--result-format` (the ticket of R37) and the tunnel (deferred).

## Open questions

None.
