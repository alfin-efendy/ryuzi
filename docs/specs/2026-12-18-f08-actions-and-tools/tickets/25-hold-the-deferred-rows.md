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

The four deferred rows (the tool memory limit, auto mode, the parked permission dialog and `edit-sandbox-settings`) are held until their phase. Demo path: none until the further platforms phase and the server and web-app phase have begun.

## Why

R9 is deferred to the further platforms phase (product-parity D16), R32 to the server and web-app phase, as its first item (D21), and R43 and R49 to the server and web-app phase (D5, D17). Spec: f08-actions-and-tools R9, R32, R43, R49.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase of each row has begun, when it is built, then each row's behaviour equals its recording. For R32 the phase's first step is a measurement of what the client sends to the hosted check, and an ADR that amends ADR 0025 and ADR 0041 (product-parity/D21), before any auto mode is offered. Verify: waits for the specs of those phases, which restate this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until their phases exist.

## Scope

Owns: actions/deferred.
Touches shared: none.
Out of scope: everything before those phases.

## Open questions

- The specs of the phases named above. The recording of R32 then also covers the tool OtherAgentsCheck of 2.1.358, which only auto mode's server calls. The further platforms phase holds R9, because a control group exists on Linux only (product-parity/D16). The server and web-app phase holds R32 (D21), R43 (D5, ADR 0076) and R49 (D17, ADR 0076).
