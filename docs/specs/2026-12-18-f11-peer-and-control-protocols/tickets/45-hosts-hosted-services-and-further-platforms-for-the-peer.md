---
id: f11-peer-and-control-protocols/45
type: story
title: "Hosts, hosted services, further platforms and server events for the peer protocols"
status: draft
blocked_by: []
covers: [R30, R32, R34, R35, R53, R55, R56, R57, R58, R62]
areas: [peer/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: Hosts, hosted services, further platforms and server events for the peer protocols

## Outcome

The import from the desktop app (R30), the desktop list scope (R32), the vendor's connectors (R34), MCP Apps (R35), host credential refresh (R53), a host's interface requests (R55), the plugin UI surface requests (R56), the browser and voice requests (R57), the cloud and remote requests (R58) and the events of a tool server (R62) exist as the reference has them. Demo path: none until the specs of their phases exist.

## Why

Three phases hold these rows. R30 is deferred to the further platforms phase, R62 until after the first release (product-parity/D52), and the other eight to the server and web-app phase. Spec: f11-peer-and-control-protocols R30, R32, R34, R35, R53, R55, R56, R57, R58, R62.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own hosts and further platforms, when each capability of R30, R32, R34, R35, R53 and R55 to R58 runs, then it behaves as the reference's row records. Verify: waits for the specs of the server and web-app phase and of the further platforms phase, which restate this criterion.
- [ ] AC2 R62: Given the phase after the first release, when McpEvents is turned on by its variable, then the Model lists the event types of the connected tool servers and subscribes to one after the user approved it, an event reaches the Model as data of its server and grants nothing, and managed `disableMcpEvents` turns it off. The cancelled ticket 63 keeps what was read of it. Verify: the tests of that phase, named when it starts.

## Test seam

No test: a placeholder that holds the deferred rows until the specs of their phases exist.

## Scope

Owns: peer/deferred.
Touches shared: none.
Out of scope: everything before the three phases.

## Open questions

- This story waits for the specs of the server and web-app phase, of the further platforms phase and of the phase after the first release, which split it by phase and restate its criteria.
