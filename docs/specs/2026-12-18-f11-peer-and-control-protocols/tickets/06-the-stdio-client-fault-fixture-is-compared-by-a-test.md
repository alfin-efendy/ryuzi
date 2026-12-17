---
id: f11-peer-and-control-protocols/06
type: story
title: "The stdio client fault fixture is compared by a test"
status: ready-for-agent
blocked_by: []
covers: [R6]
areas: [mcp/stdio-faults]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The stdio client fault fixture is compared by a test

## Outcome

`fixtures/protocols/mcp-client-faults-print.json` is compared by a test, and every difference between Ryuzi's stdio client and the recording is closed. Demo path: run the new test and read its comparison.

## Why

`fixtures/protocols/mcp-client-faults-print.json` is compared by no test. Spec: f11-peer-and-control-protocols R6.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the fixture's faulty stdio server (a non-JSON line, an early exit and a failed start), when a print run uses it, then the requests and records equal the fixture, with the substitutions of ADR 0037. Verify: a test at AS5 compares `fixtures/protocols/mcp-client-faults-print.json`.
- [ ] AC2 Every difference that the comparison shows is closed in the client, or is named in an ADR before the ticket is done. Verify: `cargo test --test mcp` passes.
- [ ] AC3 The ledger row of R6 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/stdio-faults.
Touches shared: none.
Out of scope: the tool server's own transport variants (the tickets of R7 to R9).

## Open questions

None.
