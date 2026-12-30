---
id: f15-distribution-and-support/01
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

Records what holds before the plan, so that the plan covers every requirement that is not withdrawn. Nothing is built. This family has no requirement with the state `delivered`: [ledger.md](../ledger.md) holds ten rows, all `partial` or `unmeasured`. SC1 and SC2 hold before the plan, because the spec, the surface list and the ledger exist and `spec.mjs check` passes.

## Why

Spec: f15-distribution-and-support SC1, SC2.

## Interfaces

Consumes (exists at this ticket's base):
- The spec, the surface list and the ledger of this folder (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The ledger names no `delivered` requirement, and every `in` requirement has a row. Verify: `make docs-check` prints no failure of check 2 for the family folder.
- [x] AC2 SC1 and SC2 of the spec hold. Verify: `spec.mjs check` passes on the spec, and `make docs-check` prints no failure for the folder.

## Test seam

No test: a record of work done before this plan. Its proof is the ledger and the checks it names.

## Scope

Owns: delivered.
Touches shared: none.
Out of scope: building anything.

## Open questions

None.
