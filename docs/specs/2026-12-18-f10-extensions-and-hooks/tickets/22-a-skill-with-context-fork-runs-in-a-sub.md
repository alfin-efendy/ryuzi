---
id: f10-extensions-and-hooks/22
type: story
title: "A skill with context fork runs in a sub-agent"
status: ready-for-agent
blocked_by: []
covers: [R37]
areas: [skills/fork]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: A skill with context fork runs in a sub-agent

## Outcome

A skill with `context: fork` runs in a sub-agent of its `agent` type, in the background when it says so, instead of expanding into the conversation. Demo path: invoke a forked skill and read the sub-agent's records.

## Why

Nothing records a forked skill, and Ryuzi does not read `context`, `agent` or `background`. Spec: f10-extensions-and-hooks R37.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a forked skill is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with `context: fork` and an `agent` type, then it runs in a sub-agent of that type and its result returns as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `background` true, then the skill runs in the background. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R37 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: skills/fork.
Touches shared: none.
Out of scope: What a sub-agent does once it runs (F12).

## Open questions

None.
