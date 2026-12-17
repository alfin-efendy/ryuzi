---
id: f11-peer-and-control-protocols/28
type: story
title: "mcp reset-project-choices forgets the approvals"
status: ready-for-agent
blocked_by: []
covers: [R29]
areas: [cli/mcp-reset]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: mcp reset-project-choices forgets the approvals

## Outcome

`mcp reset-project-choices` forgets every approval and rejection of the project's `.mcp.json` servers. Demo path: approve a server, run the command and start the shell.

## Why

Nothing records `mcp reset-project-choices`; Ryuzi only knows its name. Spec: f11-peer-and-control-protocols R29.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp reset-project-choices` after an approval and a rejection is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given recorded choices, then the command clears them and prints as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the choices are cleared, then the shell asks about the servers again. Verify: a test at AS2.
- [ ] AC4 The ledger row of R29 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: cli/mcp-reset.
Touches shared: none.
Out of scope: the dialog itself (the ticket of R4).

## Open questions

None.
