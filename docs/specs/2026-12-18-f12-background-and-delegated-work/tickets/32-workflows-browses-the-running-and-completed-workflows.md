---
id: f12-background-and-delegated-work/32
type: story
title: "/workflows browses the running and completed workflows"
status: ready-for-agent
blocked_by: [30]
covers: [R71]
areas: [workflow-browser]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: /workflows browses the running and completed workflows

## Outcome

R71 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: run /workflows while a workflow runs and after it ended.

## Why

The open work of R71. Spec: f12-background-and-delegated-work R71.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R71 name (existing).
- `ledger rows R66 of the family are delivered` (from 30)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R71 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R71 holds in Ryuzi: `/workflows` browses the running and completed workflows. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R71 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen.

## Scope

Owns: workflow-browser, and the state and proof of the ledger rows of R71.
Touches shared: none.
Out of scope: the Workflow tool (30).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
