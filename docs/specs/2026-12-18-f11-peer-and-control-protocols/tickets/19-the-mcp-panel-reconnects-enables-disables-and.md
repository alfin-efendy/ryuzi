---
id: f11-peer-and-control-protocols/19
type: story
title: "The /mcp panel reconnects, enables, disables and authenticates"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [mcp/panel]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The /mcp panel reconnects, enables, disables and authenticates

## Outcome

`/mcp` opens a server's details with Reconnect, Enable, Disable and Authenticate, and `/mcp reconnect`, `/mcp enable` and `/mcp disable` take a server or `all`. Demo path: open `/mcp`, choose a failed server and press Reconnect.

## Why

Reconnect, Enable, Disable and the arguments of `/mcp` (`fixtures/protocols/mcp-panel-reconnect-and-disable-120x40.json`) and Authenticate past its first rows (`fixtures/protocols/mcp-panel-authenticate-120x40.json`) are not built. Spec: f11-peer-and-control-protocols R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the panel's details of a server, then Reconnect, Enable and Disable act and draw as `fixtures/protocols/mcp-panel-reconnect-and-disable-120x40.json` records. Verify: a test at AS2 compares the fixture.
- [ ] AC2 Given `/mcp reconnect`, `/mcp enable` and `/mcp disable` with a server name or `all`, then each acts and prints as recorded. Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given Authenticate, then its screens beyond the first rows equal `fixtures/protocols/mcp-panel-authenticate-120x40.json`. Verify: a test at AS2 compares the fixture.
- [ ] AC4 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: mcp/panel.
Touches shared: none.
Out of scope: the sign-in flow behind Authenticate (the tickets of R22).

## Open questions

None.
