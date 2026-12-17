---
id: f11-peer-and-control-protocols/29
type: story
title: "Managed policy decides which tool servers may run"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [mcp/managed-policy]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Managed policy decides which tool servers may run

## Outcome

`allowedMcpServers`, `deniedMcpServers`, `managedMcpServers`, `managed-mcp.json`, `disableLocalMcpServers`, `disableDirectMcpSkills` and the allowlist variable decide which servers run. Demo path: deny a server in a managed settings file and start a print run.

## Why

Nothing records the managed server lists or `managed-mcp.json`; Ryuzi accepts the keys as known and applies none. Spec: f11-peer-and-control-protocols R31.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each key and `managed-mcp.json`, with a server allowed, denied and unlisted is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `allowedMcpServers` and `deniedMcpServers`, then a server starts or is withheld as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `managedMcpServers` and `managed-mcp.json`, then those servers start and a user scope cannot remove them. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given `disableLocalMcpServers`, `disableDirectMcpSkills` and the allowlist variable, then each acts as recorded. Verify: a test at AS1.
- [ ] AC5 The ledger row of R31 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: mcp/managed-policy.
Touches shared: none.
Out of scope: `allowManagedMcpServersOnly` (f09/R30) and permission rules (F09).

## Open questions

None.
