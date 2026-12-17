---
id: f11-peer-and-control-protocols/03
type: story
title: "--mcp-config takes JSON strings, several sources and every entry field"
status: ready-for-agent
blocked_by: []
covers: [R1]
areas: [mcp/config]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: --mcp-config takes JSON strings, several sources and every entry field

## Outcome

`--mcp-config` loads servers from several JSON files and JSON strings at once, reads every entry field the reference reads, and checks each entry against the server schema before any server starts. Demo path: run a print turn with one file and one JSON string and read `mcp_servers` in `system/init`.

## Why

Ryuzi takes one file only and refuses JSON strings, several files and the entry fields it does not read (`timeout`, `alwaysLoad`, `oauth`, `headersHelper` and others). Spec: f11-peer-and-control-protocols R1.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- The parsed entry fields of an `--mcp-config` server (`type`, `command`, `args`, `env`, `url`, `headers`, `headersHelper`, and the like), validated against the server schema before any server starts.

## Acceptance criteria

- [ ] AC1 Given `--mcp-config` with one file and one JSON string, when a print run starts, then both servers start and appear in `system/init`, as the reference does. Verify: a test at AS5 with the controlled peer.
- [ ] AC2 Given an entry that fails the server schema, then the failure is reported before any server starts. Verify: a test at AS1 compares stderr and the exit status with the reference's recorded behaviour.
- [ ] AC3 Given the entry fields `timeout`, `alwaysLoad`, `oauth` and `headersHelper`, then each is read and kept, as the reference does. Verify: a test at AS1 on the parsed configuration.
- [ ] AC4 The tests `apps/cli/tests/common/mcp.rs::inline` and `apps/cli/tests/common/mcp.rs::several`, which pin the refusals, are replaced by the cases above. Verify: the two tests are gone and `cargo test --test mcp` passes.
- [ ] AC5 The ledger row of R1 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. Servers come from `tools/mcp-peer` (AS5).

## Scope

Owns: mcp/config.
Touches shared: none.
Out of scope: the servers' transports (the tickets of R7 to R9) and the `streamable-http` type name (the ticket of R7).

## Open questions

None.
