---
id: f09-settings-and-policy/30
type: story
title: "Hold the deferred rows of settings and policy"
status: draft
blocked_by: []
covers: [R26, R32, R40, R41, R46]
areas: [settings/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: Hold the deferred rows of settings and policy

## Outcome

The five deferred rows (the Recently blocked tab, WSL inheriting Windows settings, ignoring persisted trust, the editor subcommands and the launcher-only keys) are held until their phase. Demo path: none until the daily core, the further platforms phase, and the server and web-app phase have passed.

## Why

R26 is deferred until after the daily core (product-parity/D21), R32 to the further platforms phase (D16), and R40, R41 and R46 to the server and web-app phase (D17). Spec: f09-settings-and-policy R26, R32, R40, R41, R46.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase of each row has begun, when it is built, then each row's behaviour equals its recording. Verify: waits for the specs of those phases, which restate this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until their phases exist.

## Scope

Owns: settings/deferred.
Touches shared: none.
Out of scope: Everything before those phases.

## Open questions

- The specs of the phases named above.
