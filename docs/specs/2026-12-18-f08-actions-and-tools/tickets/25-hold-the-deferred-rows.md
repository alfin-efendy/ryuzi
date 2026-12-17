---
id: f08-actions-and-tools/25
type: story
title: "Hold the deferred rows of actions and tools"
status: draft
blocked_by: []
covers: [R9, R32, R43, R49]
areas: [actions/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: Hold the deferred rows of actions and tools

## Outcome

The four deferred rows (the tool memory limit, auto mode, the parked permission dialog and `edit-sandbox-settings`) are held until their phase. Demo path: none until the further platforms phase, the daily core, and the server and web-app phase have passed.

## Why

R9 is deferred to the further platforms phase (product-parity D16), R32 until after the daily core (D21), and R43 and R49 to the server and web-app phase (D5, D17). Spec: f08-actions-and-tools R9, R32, R43, R49.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase of each row has begun, when it is built, then each row's behaviour equals its recording. Verify: waits for the specs of those phases, which restate this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until their phases exist.

## Scope

Owns: actions/deferred.
Touches shared: none.
Out of scope: everything before those phases.

## Open questions

- The specs of the phases named above.
