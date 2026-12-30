---
id: f12-background-and-delegated-work/36
type: task
title: "Delivered before this plan"
status: done
blocked_by: []
covers: [R2, R13, R27, R29, R31, R37, SC1, SC2]
areas: [delivered-record]
size: XS
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: Delivered before this plan

## Outcome

The requirements that Ryuzi already delivers are recorded in one place, so that every requirement of the family is covered. This ticket adds no work. Demo path: open `ledger.md` and read the rows R2, R13, R27, R29, R31, R37.

## Why

A record, because `tickets.mjs` requires every requirement to be covered (root spec D29). Spec: f12-background-and-delegated-work R2, R13, R27, R29, R31, R37, SC1, SC2.

## Interfaces

Consumes (exists at this ticket's base):
- The proofs of the delivered rows in the family's `ledger.md` (existing).
Produces (exact, because the ledger and the index build on it):
- `delivered rows R2, R13, R27, R29, R31, R37 are recorded in ledger.md`

## Acceptance criteria

- [x] AC1 Each delivered row of `ledger.md` (R2, R13, R27, R29, R31, R37) names a proof. Verify: `make docs-check` prints no failure of check 2 for the family folder.
- [x] AC2 SC1 and SC2 of the family spec hold: every row of the surface list has its requirement, and `spec.mjs check` passes. Verify: `spec.mjs check` on `spec.md`.

## Test seam

No test: a record of work delivered before this plan, which points at `ledger.md`.

## Scope

Owns: delivered-record.
Touches shared: none.
Out of scope: any new work, and any change of a proof.

## Open questions

None.
