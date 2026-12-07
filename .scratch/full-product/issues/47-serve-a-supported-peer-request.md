# P33: Serve a supported peer request

ID: P33

Status: ready-for-agent

Milestone: M5

Families: F11

Seams: S1, S5

Requires gates: D0, M3, M4

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Negotiate on the public server entry, handle one supported request and a malformed or cancelled one. Correlate responses and shut down cleanly without executing unsupported requests.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, M4; controlled client.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
