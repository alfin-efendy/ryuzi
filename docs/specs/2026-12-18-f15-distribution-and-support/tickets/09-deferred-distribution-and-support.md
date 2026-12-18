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

Every row is `deferred`. R7, R8, R11, R12, R14, R15, R16, R20 and R21 wait for the phase after the first release (product-parity/D11, D13, D14, D15, D22). R10 waits for the server and web-app phase (product-parity/D5, D10, ADR 0076). R24 waits for the further platforms phase (product-parity/D16). Spec: f15-distribution-and-support.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase that a row waits for, when that phase's spec is approved, then this story is rewritten and split by capability, and each new story's criteria are restated against that spec. Verify: read the new stories, and run `tickets.mjs check` on the folder.

## Test seam

No test: a placeholder that holds the deferred rows until their phases begin.

## Scope

Owns: distribution/deferred.
Touches shared: none.
Out of scope: everything in the first release.

## Open questions

- The phases after the first release have no spec yet. This story is rewritten, split by capability and its criteria restated when they do.
