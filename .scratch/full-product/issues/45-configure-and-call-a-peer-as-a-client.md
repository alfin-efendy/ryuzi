# P31: Configure and call a peer as a client

ID: P31

Status: ready-for-agent

Milestone: M5

Families: F09, F11

Seams: S1, S4, S5

Requires gates: D0, M3, M4

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Add/list/select an MCP peer, negotiate a capability, cancel its request and remove it. Unknown capabilities and a disconnect produce no success or widened grant.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C09](09-characterize-settings-and-policy.md), [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, M4; controlled peer.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
