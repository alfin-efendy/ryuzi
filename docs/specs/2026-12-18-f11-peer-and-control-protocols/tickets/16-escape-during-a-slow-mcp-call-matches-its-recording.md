---
id: f11-peer-and-control-protocols/16
type: story
title: "Escape during a slow MCP call matches its recording"
status: ready-for-agent
blocked_by: []
covers: [R18]
areas: [mcp/escape-cancel]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: Escape during a slow MCP call matches its recording

## Outcome

`fixtures/protocols/mcp-slow-call-escape-120x40.json` is compared by a test, and the Escape cancel of a slow call matches it. Demo path: call a slow peer tool in the shell and press Escape.

## Why

The fixture `fixtures/protocols/mcp-slow-call-escape-120x40.json` is compared by no test. Spec: f11-peer-and-control-protocols R18.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a slow MCP call in the shell, when Escape is pressed, then `notifications/cancelled` reaches the server before the next prompt, as the fixture records. Verify: a test at AS2 compares `fixtures/protocols/mcp-slow-call-escape-120x40.json`.
- [ ] AC2 Every difference that the comparison shows is closed. Verify: `cargo test --test terminal_mcp` passes.
- [ ] AC3 The ledger row of R18 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: mcp/escape-cancel.
Touches shared: none.
Out of scope: Escape at other prompts (F02).

## Open questions

None.
