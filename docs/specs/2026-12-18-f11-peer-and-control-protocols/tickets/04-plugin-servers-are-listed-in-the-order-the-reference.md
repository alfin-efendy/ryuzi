---
id: f11-peer-and-control-protocols/04
type: story
title: "Plugin servers are listed in the order the reference lists them"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [mcp/scopes]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Plugin servers are listed in the order the reference lists them

## Outcome

The servers of every source are listed in the reference's scope order, with a plugin's servers before the user scope, in print mode and in the shell. Demo path: start a print run with a plugin, a user and a project server and read `mcp_servers` in `system/init`.

## Why

Plugin servers are listed last where the reference lists them before the user scope, and the precedence in the shell is read from the code and not measured. Spec: f11-peer-and-control-protocols R3.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the scope order and the precedence of a name declared in several scopes in the interactive shell is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a plugin, a user, a project, a local and a command-line server, when a print run starts, then they are listed in the recorded order. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given one name declared in the project and local scopes, when the shell starts, then the recorded declaration wins. Verify: a test at AS2 compares the fixture.
- [ ] AC4 The ledger row of R3 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: mcp/scopes.
Touches shared: none.
Out of scope: the project approval question (the ticket of R4) and what a plugin declares (F10).

## Open questions

None.
