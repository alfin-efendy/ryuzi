---
id: f13-host-handoff/08
type: story
title: "Hand a Session to an editor or desktop host, and the Linux and macOS terminals"
status: draft
blocked_by: []
covers: [R4, R8, R9, R10, R11, R12, R13, R14, R15]
areas: [host/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: Hand a Session to an editor or desktop host, and the Linux and macOS terminals

## Outcome

The editor integration (R8 to R12), the desktop handoff and the desktop host's variables (R13, R14), the Linux clipboard tools (R4) and the Linux and macOS terminal choice of a deep link (R15) exist as the reference has them. Demo path: none until the specs of the server and web-app phase and of the further platforms phase exist.

## Why

R4 and R15 are deferred to the further platforms phase, and R8 to R14 to the server and web-app phase. Spec: f13-host-handoff R4, R8, R9, R10, R11, R12, R13, R14, R15.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own editor extension, desktop app and further platforms, when each capability of the nine rows runs, then it behaves as the reference's row records. Verify: waits for the specs of the server and web-app phase and of the further platforms phase, which restate this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until the specs of their phases exist.

## Scope

Owns: host/deferred.
Touches shared: none.
Out of scope: everything before the server and web-app phase and the further platforms phase.

## Open questions

- The specs of the server and web-app phase and of the further platforms phase do not exist yet. This story is rewritten, and its criteria restated, when they are approved.
