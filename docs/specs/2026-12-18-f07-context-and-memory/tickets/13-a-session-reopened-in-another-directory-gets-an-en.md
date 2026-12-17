---
id: f07-context-and-memory/13
type: story
title: "A Session reopened in another directory gets an environment update"
status: ready-for-agent
blocked_by: []
covers: [R22, R50]
areas: [context/environment-update]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: A Session reopened in another directory gets an environment update

## Outcome

A Session reopened in another working directory keeps its first environment message and appends an environment update that names the new directory and the old one. Demo path: resume a print Session from another directory and read the first request.

## Why

Ryuzi sends no environment update on a reopen (ADR 0048), though the recording exists. Spec: f07-context-and-memory R22, R50.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/sessions/print-reopen-environment-update.json`, when the Session is reopened in another working directory, then the first request keeps the first environment message and ends with the update as recorded, with the cache marker as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given a reopen in the same directory, when the first request is sent, then no update is added, as recorded. Verify: the same test.
- [ ] AC3 The ledger row of R22 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC4 R50: `/cd <path>` moves the Session to another working directory. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R50 names that test as its proof.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/environment-update.
Touches shared: none.
Out of scope: storing the Session (F06).

## Hints (may be stale)

The update builder is shared with 14; the existing tests are in `apps/cli/tests/context.rs`.

## Open questions

None.
