---
id: f13-host-handoff/01
type: task
title: "Delivered before this plan"
status: done
blocked_by: []
covers: [SC1, SC2]
areas: [delivered]
size: XS
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 01: Delivered before this plan

## Outcome

Records what holds before the plan, so that the plan covers every id that is not withdrawn. No requirement of this family has the state `delivered`: [ledger.md](../ledger.md) holds only `unmeasured` rows. Nothing is built. SC1 and SC2 hold before the plan, because the spec, the surface list and the ledger exist and `spec.mjs check` passes.

## Why

Spec: f13-host-handoff SC1, SC2.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 `ledger.md` holds no row with the state `delivered`, and every one of its rows names a work ticket of this set. Verify: `make docs-check` prints no failure of check 2 for the family folder.
- [x] AC2 SC1 and SC2 of the spec hold. Verify: `spec.mjs check` passes on the spec, and `make docs-check` prints no failure for the folder.

## Test seam

No test: a record of work done before this plan. Its proof is the check of the folder.

## Scope

Owns: delivered.
Touches shared: none.
Out of scope: building anything.

## Open questions

None.
