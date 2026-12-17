---
id: f11-peer-and-control-protocols/12
type: story
title: "MCP timeouts, batches, waits and retries follow their variables"
status: ready-for-agent
blocked_by: []
covers: [R12]
areas: [mcp/timeouts]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: MCP timeouts, batches, waits and retries follow their variables

## Outcome

Connecting, waiting and calling follow the timeout, batch, wait-before-input, retry and discovery-cache variables, and a refused connection is retried on the recorded schedule. Demo path: set `MCP_TIMEOUT` to a short value and start a print run against a slow server.

## Why

`fixtures/protocols/mcp-http-refused-retries-print.json` is compared by no test, and Ryuzi reads none of the timeout, batch, wait and discovery-cache variables. Spec: f11-peer-and-control-protocols R12.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a refused connection, then the retries follow the schedule of `fixtures/protocols/mcp-http-refused-retries-print.json`. Verify: a test at AS5 compares the fixture.
- [ ] AC2 Given each of the timeout, batch, wait-before-input and discovery-cache variables that the register row of R12 names, then it changes the behaviour as the reference does. Verify: a test at AS5 for each variable.
- [ ] AC3 Given a server that never answers, then the call ends at its timeout and is cancelled in the same session, as `tests/mcp_http.rs::timeout_cancels_in_the_same_session` pins. Verify: `cargo test --test mcp_http` passes.
- [ ] AC4 The ledger row of R12 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/timeouts.
Touches shared: none.
Out of scope: the Escape cancel of a slow call (the ticket of R18).

## Open questions

None.
