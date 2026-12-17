---
id: f15-distribution-and-support/09
type: story
title: "Install, update, import, purge and the rest of the report wait for their phases"
status: draft
blocked_by: []
covers: [R7, R8, R10, R11, R12, R14, R15, R16, R20, R21, R24]
areas: [distribution/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Install, update, import, purge and the rest of the report wait for their phases

## Outcome

The installer, the updater and its channels, import, purge, the report's installation facts, connectivity check and organization lines, `/doctor`, `/heapdump` and the further platforms work as the reference's do. Demo path: none until the phases they wait for exist.

## Why

Every row is `deferred`: R7, R8, R11, R12, R14, R15, R16, R20 and R21 after the first release (product-parity/D11, D13, D14, D15, D22), R10 for the server and web-app phase, R24 for the further platforms phase. Spec: f15-distribution-and-support.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase a row waits for, when it starts, then this story is rewritten and split by capability with criteria restated. Verify: waits for that phase's spec.

## Test seam

No test: a placeholder that holds the deferred rows until their phases begin.

## Scope

Owns: distribution/deferred.
Touches shared: none.
Out of scope: everything in the first release.

## Open questions

- The phases after the first release have no spec yet. This story is rewritten, split by capability and its criteria restated when they do.
