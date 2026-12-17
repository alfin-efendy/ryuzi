---
id: f11-peer-and-control-protocols/21
type: story
title: "A server's sign-in is refreshed and kept in a protected store"
status: ready-for-agent
blocked_by: [20]
covers: [R22]
areas: [mcp/oauth-store]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: A server's sign-in is refreshed and kept in a protected store

## Outcome

The token of a signed-in server is refreshed before it expires or after a 401, and the state is kept per server in the protected store ADR 0050 names. Demo path: expire a stored token and call a peer tool.

## Why

Refresh and the protected store are not built. Spec: f11-peer-and-control-protocols R22, with ADR 0050.

## Interfaces

Consumes (exists at this ticket's base):
- The registration, loopback callback and token exchange of ticket 20.
- The code and tests of the executable as they stand (existing).
Produces:
- The per-server sign-in state in the protected store of ADR 0050, and the refresh of its token before expiry or after a 401.

## Acceptance criteria

- [ ] AC1 Given an expired token and a refresh token, then the client refreshes and retries the call once, as the recording of the previous ticket shows. Verify: a test at AS5 compares that fixture.
- [ ] AC2 Given a refresh that fails, then the server is shown as needing sign-in. Verify: a test at AS5.
- [ ] AC3 Given two servers, then each has its own state and the profile's files never hold a token in the clear. Verify: a test at AS5 reads the profile after the run.
- [ ] AC4 The ledger row of R22 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/oauth-store.
Touches shared: none.
Out of scope: the command-line sign-in (the ticket of R23).

## Open questions

None.
