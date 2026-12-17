---
id: f11-peer-and-control-protocols/22
type: story
title: "mcp login and mcp logout sign a server in and out"
status: ready-for-agent
blocked_by: [21]
covers: [R23]
areas: [cli/mcp-login]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: mcp login and mcp logout sign a server in and out

## Outcome

`ryuzi mcp login <name>` (with `--no-browser`) signs in to a server, and `ryuzi mcp logout <name>` clears its stored sign-in. Demo path: run `mcp login` against a peer that needs a sign-in.

## Why

Nothing records `mcp login` or `mcp logout`; Ryuzi only knows their names. Spec: f11-peer-and-control-protocols R23.

## Interfaces

Consumes (exists at this ticket's base):
- The per-server sign-in state and token refresh of ticket 21, kept in the store of ADR 0050.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp login` with and without `--no-browser`, and `mcp logout` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a server that needs a sign-in, then `mcp login <name>` prints and exits as recorded, and with `--no-browser` it prints the address instead of opening it. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `mcp logout <name>`, then the stored sign-in is cleared and the output equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R23 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: cli/mcp-login.
Touches shared: none.
Out of scope: XAA (the ticket of R24).

## Open questions

None.
