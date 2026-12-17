---
id: f10-extensions-and-hooks/21
type: story
title: "Skill front matter keys match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R35, R36]
areas: [skills/front-matter]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: Skill front matter keys match their fixtures

## Outcome

A skill's front matter `model`, `effort`, `shell`, `when_to_use`, `paths`, `disallowed-tools` and `version` act as the reference reads them, and the keys of R35 are compared by their fixtures. Demo path: invoke a skill with `model` and `effort` set and read the request.

## Why

Nothing records the second set of keys, and two fixtures of the first set are named by no test. Spec: f10-extensions-and-hooks R35, R36.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a skill's `model`, `effort`, `shell`, `when_to_use`, `paths`, `disallowed-tools` and `version` keys is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `tests/fixtures/extensions/skill-front-matter-print.json` and `tests/fixtures/extensions/skill-allowed-tools-120x40.json`, then tests name and compare them. Verify: `cargo test` names both fixtures.
- [ ] AC3 Given a skill with `model` and `effort`, then its invocation uses them as recorded. Verify: a test at AS1 compares the request.
- [ ] AC4 Given `shell`, `when_to_use`, `paths`, `disallowed-tools` and `version`, then each acts as recorded. Verify: a test per key at AS5.
- [ ] AC5 The ledger rows of R35, R36 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS5 of the root spec: print runs and versioned skill folders in a temporary profile.

## Scope

Owns: skills/front-matter.
Touches shared: none.
Out of scope: Forked skills (22) and inline shell (17).

## Open questions

None.
