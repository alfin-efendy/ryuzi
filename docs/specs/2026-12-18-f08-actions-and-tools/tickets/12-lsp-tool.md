---
id: f08-actions-and-tools/12
type: story
title: "The LSP tool answers once a language server has connected"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [tools/lsp]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: The LSP tool answers once a language server has connected

## Outcome

Once a language server has connected, the LSP tool answers definition, reference, symbol and hover operations. Demo path: connect a test language server in a print run, call each operation and compare each result with its recording.

## Why

Nothing records the LSP tool, and Ryuzi has none. Spec: f08-actions-and-tools R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's LSP tool, its gate and its four operations is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given no language server has connected, then the LSP tool is not offered. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given a connected language server, when each operation runs, then the result and the schema equal the recording. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger row of R17 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/lsp.
Touches shared: the tool registry (one entry).
Out of scope: installing or configuring a language server (F10).

## Open questions

None.
