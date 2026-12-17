---
id: f08-actions-and-tools/07
type: story
title: "WebFetch and WebSearch follow their variables"
status: ready-for-agent
blocked_by: []
covers: [R18, R19]
areas: [tools/web]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: WebFetch and WebSearch follow their variables

## Outcome

The WebFetch tool follows the WebFetch variables and the WebSearch tool follows the web search variables, within the deviations of ADR 0042 and ADR 0057. Demo path: set each variable in a print run against a local page and compare each result with its recording.

## Why

The variables of both tools are neither measured nor read. Spec: f08-actions-and-tools R18, R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's WebFetch variables and web search variables is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each WebFetch variable, when a call runs against a local page, then the result equals the recording as far as ADR 0042 allows. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given each web search variable, when a call runs, then the request and the result equal the recording as far as ADR 0057 allows. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger rows of R18, R19 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/web.
Touches shared: none.
Out of scope: the WebFetch and WebSearch prompts (16).

## Open questions

None.
