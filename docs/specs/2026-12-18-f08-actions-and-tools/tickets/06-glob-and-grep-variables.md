---
id: f08-actions-and-tools/06
type: story
title: "Glob and Grep follow their variables"
status: ready-for-agent
blocked_by: []
covers: [R14, R15]
areas: [tools/search]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Glob and Grep follow their variables

## Outcome

The Glob tool follows the variables for hidden files, ignore files and its timeout, and the Grep tool follows the ripgrep and native-search variables. Demo path: set each variable in a print run and compare each result with its recording.

## Why

The variables of both tools are neither measured nor read. Spec: f08-actions-and-tools R14, R15.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Glob and Grep variables is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each Glob variable, when a Glob call runs, then the files listed and the timeout equal the recording. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given each ripgrep and native-search variable, when a Grep call runs in each output mode, then the result equals the recording. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger rows of R14, R15 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/search.
Touches shared: none.
Out of scope: the tool inputs that the existing tests already compare.

## Open questions

None.
