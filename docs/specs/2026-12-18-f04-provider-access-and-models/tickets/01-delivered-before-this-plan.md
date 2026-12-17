---
id: f04-provider-access-and-models/01
type: task
title: "Delivered before this plan"
status: done
blocked_by: []
covers: [R2, R4, R6, R7, R8, R9, R23, R24, R32, R33, R46, R48, R49, R50, R51, R53, SC1, SC2]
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

Records the requirements of this family that Ryuzi already delivers, so that the plan covers every requirement that is not withdrawn. Nothing is built. The proof of each requirement is in [ledger.md](../ledger.md), in the rows with the state `delivered`. SC1 and SC2 hold before the plan, because the spec, the surface list and the ledger exist and `spec.mjs check` passes.

## Why

Spec: f04-provider-access-and-models R2, R4, R6, R7, R8, R9, R23, R24, R32, R33, R46, R48, R49, R50, R51, R53, SC1, SC2.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 Each of the 16 delivered requirements has a ledger row with the state `delivered` and a proof that names an existing test. Verify: `make docs-check` prints no failure of check 2 for the family folder.
- [x] AC2 SC1 and SC2 of the spec hold. Verify: `spec.mjs check` passes on the spec, and `make docs-check` prints no failure for the folder.

## Test seam

No test: a record of work done before this plan. Its proofs are the tests that the ledger names.

## Scope

Owns: delivered.
Touches shared: none.
Out of scope: building anything, and re-checking the proofs beyond `make docs-check`.

## Open questions

None.
