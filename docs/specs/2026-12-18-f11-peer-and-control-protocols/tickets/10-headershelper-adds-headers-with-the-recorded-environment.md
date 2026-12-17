---
id: f11-peer-and-control-protocols/10
type: story
title: "headersHelper adds headers with the recorded environment"
status: ready-for-agent
blocked_by: [03]
covers: [R10]
areas: [mcp/headers-helper]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: headersHelper adds headers with the recorded environment

## Outcome

A remote server's `headersHelper` script runs and its headers are added to the request, beside the expanded `headers`. Demo path: run a print turn with a `headersHelper` and read the headers the peer received.

## Why

Ryuzi refuses `headersHelper`, which `tests/fixtures/protocols/mcp-http-headers-and-helper-print.json` records. Spec: f11-peer-and-control-protocols R10.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given an entry with `headersHelper`, when the client connects, then the script runs with the recorded environment and its headers reach the server, as the fixture records. Verify: a test at AS5 compares `tests/fixtures/protocols/mcp-http-headers-and-helper-print.json`.
- [ ] AC2 Given a script that fails or prints no JSON, then the connection ends as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 The refusal of `headersHelper` is removed from the configuration reader. Verify: `cargo test --test mcp` passes.
- [ ] AC4 The ledger row of R10 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/headers-helper.
Touches shared: none.
Out of scope: the expansion of `${VAR}` in headers (pinned by `apps/cli/tests/mcp_http.rs::expansion`) and the sign-in headers (the tickets of R22).

## Open questions

None.
