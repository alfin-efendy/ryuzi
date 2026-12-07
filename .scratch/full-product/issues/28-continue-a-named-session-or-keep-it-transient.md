# P14: Continue a named Session, or keep it transient

ID: P14

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: P13

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Create two Sessions, list and resume the selected one after restart, retaining route restrictions. A no-persistence run is absent after restart; a damaged tail is reported rather than silently dropped as success.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
