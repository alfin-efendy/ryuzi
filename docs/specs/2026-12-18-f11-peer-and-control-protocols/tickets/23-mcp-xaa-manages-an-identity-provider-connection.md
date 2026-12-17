---
id: f11-peer-and-control-protocols/23
type: story
title: "mcp xaa manages an identity provider connection"
status: ready-for-agent
blocked_by: [21]
covers: [R24]
areas: [cli/mcp-xaa]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: mcp xaa manages an identity provider connection

## Outcome

With `RYUZI_ENABLE_XAA` set, `mcp xaa setup`, `login`, `show` and `clear` manage an identity provider connection, and `mcp add --xaa` makes a server sign in through it. Demo path: run `mcp xaa setup` and `mcp xaa show`.

## Why

Nothing records XAA, and Ryuzi does not have it. Spec: f11-peer-and-control-protocols R24.

## Interfaces

Consumes (exists at this ticket's base):
- The per-server sign-in state and token refresh of ticket 21, kept in the store of ADR 0050.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp xaa` with its four subcommands and `mcp add --xaa`, with the variable on and off is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the variable is off, then the subcommand is refused as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the variable is on, then `setup`, `login`, `show` and `clear` print and change the connection as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given `mcp add --xaa`, then the server entry and its sign-in follow the recording. Verify: a test at AS5 compares the fixture.
- [ ] AC5 The ledger row of R24 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: cli/mcp-xaa.
Touches shared: none.
Out of scope: `mcp add` options other than `--xaa` (the ticket of R25).

## Open questions

None.
