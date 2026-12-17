---
id: f08-actions-and-tools/05
type: story
title: "Read takes pages and follows the read limit variables"
status: ready-for-agent
blocked_by: []
covers: [R11]
areas: [tools/read]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Read takes pages and follows the read limit variables

## Outcome

The Read tool reads a PDF by `pages` and follows the read limit variables, with `allow_large` as recorded. Demo path: read a PDF by page range and a file over the limit in a print run and compare the results with the recordings.

## Why

Ryuzi's Read has no `pages` input, and the read limit variables are not measured. Spec: f08-actions-and-tools R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Read of a PDF by `pages`, its read limit variables and `allow_large` is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a PDF and a `pages` range, when the print run decides the call, then the result and the schema equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given each read limit variable and a file over its limit, then the result equals the recording, with and without `allow_large`. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger row of R11 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/read.
Touches shared: none.
Out of scope: the prompt for a read outside the working directories (16).

## Open questions

None.
