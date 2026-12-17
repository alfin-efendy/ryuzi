---
id: f11-peer-and-control-protocols/44
type: story
title: "A programmatic client names itself in the request headers"
status: ready-for-agent
blocked_by: []
covers: [R54]
areas: [control/identification]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: A programmatic client names itself in the request headers

## Outcome

The entrypoint, the SDK version and the client application reach the request headers, and two variables ask for extra Session state and start-up records. Demo path: run with the SDK variables set and read the headers of the first request.

## Why

Nothing records the entrypoint and SDK identification in the request headers or the two opt-in variables. Spec: f11-peer-and-control-protocols R54.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the entrypoint and SDK identification headers and the two opt-in variables is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the entrypoint, SDK version and client-application variables, then the request headers carry them as recorded, with the product names substituted (ADR 0037, ADR 0004). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the two opt-in variables, then the extra Session state and start-up records appear as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R54 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: control/identification.
Touches shared: none.
Out of scope: the headers every request carries (F04).

## Open questions

None.
