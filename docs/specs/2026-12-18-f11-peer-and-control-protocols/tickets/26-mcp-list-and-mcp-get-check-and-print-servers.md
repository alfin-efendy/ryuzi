---
id: f11-peer-and-control-protocols/26
type: story
title: "mcp list and mcp get check and print servers"
status: ready-for-agent
blocked_by: []
covers: [R27]
areas: [cli/mcp-list]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: mcp list and mcp get check and print servers

## Outcome

`mcp list` checks and lists every configured server with its state, and `mcp get <name>` prints one server's details, with servers waiting for approval shown as pending and not connected. Demo path: add a stdio server and run `mcp list` and `mcp get`.

## Why

Ryuzi does not run `mcp list` or `mcp get`. Spec: f11-peer-and-control-protocols R27.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given servers of each scope, then `mcp list` prints each with its state as `fixtures/protocols/mcp-cli-add-list-get-remove.json` records. Verify: a test at AS1 compares the fixture.
- [ ] AC2 Given a stdio server, then `mcp get <name>` prints its details as `fixtures/protocols/mcp-cli-stdio-add-list-get-remove.json` records. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a `.mcp.json` server waiting for approval, then it is shown as pending and not connected. Verify: a test at AS1.
- [ ] AC4 The ledger row of R27 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: cli/mcp-list.
Touches shared: none.
Out of scope: `mcp add` and `mcp remove` (the tickets of R25 and R28).

## Open questions

None.
