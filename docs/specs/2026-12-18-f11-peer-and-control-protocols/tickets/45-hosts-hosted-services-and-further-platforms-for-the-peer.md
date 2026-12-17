---
id: f11-peer-and-control-protocols/45
type: story
title: "Hosts, hosted services and further platforms for the peer protocols"
status: draft
blocked_by: []
covers: [R30, R32, R34, R35, R38, R53, R55, R56, R57, R58]
areas: [peer/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: Hosts, hosted services and further platforms for the peer protocols

## Outcome

The import from the desktop app (R30), the desktop list scope (R32), the vendor's connectors (R34), MCP Apps (R35), the session tunnel (R38), host credential refresh (R53), a host's interface requests (R55), the plugin UI surface requests (R56), the browser and voice requests (R57) and the cloud and remote requests (R58) exist as the reference has them. Demo path: none until the specs of the server and web-app phase and of the further platforms phase exist.

## Why

R30 is deferred to the further platforms phase, and the other nine rows to the server and web-app phase. Spec: f11-peer-and-control-protocols R30, R32, R34, R35, R38, R53, R55, R56, R57, R58.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own hosts and further platforms, when each capability of the ten rows runs, then it behaves as the reference's row records. Verify: waits for the specs of the server and web-app phase and of the further platforms phase, which restate this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until the specs of their phases exist.

## Scope

Owns: peer/deferred.
Touches shared: none.
Out of scope: everything before the server and web-app phase and the further platforms phase.

## Open questions

- The specs of the server and web-app phase and of the further platforms phase do not exist yet. This story is rewritten, and its criteria restated, when they are approved.
