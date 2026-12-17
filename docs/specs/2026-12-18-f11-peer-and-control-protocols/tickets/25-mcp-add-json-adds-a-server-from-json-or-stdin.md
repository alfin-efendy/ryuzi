---
id: f11-peer-and-control-protocols/25
type: story
title: "mcp add-json adds a server from JSON or stdin"
status: ready-for-agent
blocked_by: []
covers: [R26]
areas: [cli/mcp-add-json]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: mcp add-json adds a server from JSON or stdin

## Outcome

`mcp add-json <name> <json>` adds a server from a JSON string, or from stdin with `-`, to a scope. Demo path: pipe a server entry to `mcp add-json name -` and read the settings file.

## Why

Nothing records `mcp add-json`; Ryuzi only knows its name. Spec: f11-peer-and-control-protocols R26.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp add-json` with a string, with `-` and with an invalid entry is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a valid JSON string or stdin, then the entry is written to the scope as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given an invalid entry, then the output and exit status equal the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R26 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: cli/mcp-add-json.
Touches shared: none.
Out of scope: `mcp add` (the ticket of R25).

## Open questions

None.
