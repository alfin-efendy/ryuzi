---
id: f10-extensions-and-hooks/24
type: story
title: "/skill-doctor shows unused skills"
status: ready-for-agent
blocked_by: []
covers: [R41]
areas: [skills/doctor]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: /skill-doctor shows unused skills

## Outcome

`/skill-doctor` shows which loaded skills are unused and cost context. Demo path: open the shell with three skills, use one and run `/skill-doctor`.

## Why

Nothing records `/skill-doctor` and Ryuzi does not have it. Spec: f10-extensions-and-hooks R41.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/skill-doctor` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given loaded skills of which some are unused, when `/skill-doctor` runs, then the screen equals the recording. Verify: a test at AS2 compares the fixture.
- [ ] AC3 The ledger row of R41 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, as the root spec defines it.

## Scope

Owns: skills/doctor.
Touches shared: none.
Out of scope: The skills panel (23).

## Open questions

None.
