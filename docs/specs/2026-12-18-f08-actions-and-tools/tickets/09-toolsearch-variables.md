---
id: f08-actions-and-tools/09
type: story
title: "ToolSearch follows the tool search variables"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [tools/tool-search]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: ToolSearch follows the tool search variables

## Outcome

Deferred tools are offered and loaded as the tool search variables decide, within the deviation of ADR 0058. Demo path: set each variable in a print run and compare the offered tools and the lookup results with the recordings.

## Why

The tool search variables are neither measured nor read. Spec: f08-actions-and-tools R22.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's tool search variables is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each tool search variable, when a Session starts and a `select:` lookup and a keyword search run, then the offered tools and the results equal the recording as far as ADR 0058 allows. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 The ledger row of R22 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/tool-search.
Touches shared: none.
Out of scope: `--tools` (10).

## Open questions

None.
