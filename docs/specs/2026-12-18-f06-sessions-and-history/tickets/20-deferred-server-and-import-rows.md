---
id: f06-sessions-and-history/20
type: story
title: "Hold the deferred rows of sessions and history"
status: draft
blocked_by: []
covers: [R27, R33, R37]
areas: [sessions/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Hold the deferred rows of sessions and history

## Outcome

The three deferred rows (`desktopSessionCleanupPeriodDays`, the remote worker's transcript loading and `import-conversations`) are held until their phase. Demo path: none until the desktop app, the server and web-app phase, and the first release have passed.

## Why

R27 and R33 are deferred to the server and web-app phase (product-parity D17, D5), and R37 until after the first release (D15). Spec: f06-sessions-and-history R27, R33, R37.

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

Owns: sessions/deferred.
Touches shared: none.
Out of scope: everything before those phases.

## Open questions

None.
