---
id: f04-provider-access-and-models/19
type: story
title: "A Model the account cannot use falls back along the recorded ladder"
status: ready-for-agent
blocked_by: []
covers: [R29]
areas: [selection/access-fallback]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A Model the account cannot use falls back along the recorded ladder

## Outcome

When the account cannot use the selected Model, the run falls back along the recorded ladder, unless the variables turn the fallback or its memory off. Demo path: refuse the Model at the recording endpoint and read the next request.

## Why

Row R29 is unmeasured: nothing records the fallback, and Ryuzi has none. Spec: f04-provider-access-and-models R29 (the overload fallback is F05's).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the Model-access fallback, its ladder and the two variables is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the endpoint refuses the Model, then the next request names the recorded Model, and with each variable set it does not. Verify: a test at the recording endpoint compares the fixture.
- [ ] AC3 The ledger row of R29 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Scope

Owns: selection/access-fallback.
Touches shared: none.
Out of scope: `--fallback-model` and the overload fallback (F05).

## Open questions

None.
