---
id: f11-peer-and-control-protocols/27
type: story
title: "mcp remove takes -s"
status: ready-for-agent
blocked_by: []
covers: [R28]
areas: [cli/mcp-remove]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: mcp remove takes -s

## Outcome

`mcp remove <name> -s <scope>` removes a server from the named scope, and without `-s` from the one scope that holds it. Demo path: add the same name to two scopes and remove one with `-s`.

## Why

`-s` is refused. Spec: f11-peer-and-control-protocols R28.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp remove` with `-s` for each scope and for a scope that does not hold the name is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `-s` with a scope that holds the name, then only that entry is removed. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `-s` with a scope that does not hold it, then the output and exit status equal the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The existing cases `tests/cli_mcp.rs::remove_ambiguous_name_keeps_all_scopes` and `tests/cli_mcp.rs::remove_missing_lists_existing_names` still pass. Verify: `cargo test --test cli_mcp` passes.
- [ ] AC5 The ledger row of R28 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: cli/mcp-remove.
Touches shared: none.
Out of scope: `mcp add` (the ticket of R25).

## Open questions

None.
