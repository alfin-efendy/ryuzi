# P32: Isolate peer authentication

ID: P32

Status: ready-for-human

Milestone: M5

Families: F11

Seams: S1, S5

Requires gates: D0, M3, M4

Predecessors: P31

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P31: Configure and call a peer as a client](45-configure-and-call-a-peer-as-a-client.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Log in to one peer, cancel or expire a challenge, then disconnect. A second peer never receives its credential; distinguish an offline fixture from live authentication.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P31](45-configure-and-call-a-peer-as-a-client.md); authorized peer for live proof.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
