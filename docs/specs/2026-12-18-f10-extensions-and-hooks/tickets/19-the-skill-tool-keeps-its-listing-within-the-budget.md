---
id: f10-extensions-and-hooks/19
type: story
title: "The Skill tool keeps its listing within the budget"
status: ready-for-agent
blocked_by: []
covers: [R33]
areas: [skills/listing-budget]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The Skill tool keeps its listing within the budget

## Outcome

The Skill tool's listing of available skills stays within `skillListingBudgetFraction` and `skillListingMaxDescChars`. Demo path: set both keys, print a turn with many skills and read the tool's description in the request.

## Why

The two keys are not read. Spec: f10-extensions-and-hooks R33.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the two listing budget keys of the Skill tool is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `skillListingMaxDescChars`, then each skill description in the listing is cut at that length as recorded. Verify: a test at AS1 compares the request.
- [ ] AC3 Given `skillListingBudgetFraction`, then the listing is shortened to its share of the context as recorded. Verify: a test at AS1 compares the request.
- [ ] AC4 The ledger row of R33 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests.

## Scope

Owns: skills/listing-budget.
Touches shared: none.
Out of scope: The call of the tool, which is delivered.

## Open questions

None.
