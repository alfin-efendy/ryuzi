# P13: Recover a Session without repeating an Action

ID: P13

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Define when a durable start/result is recorded and how exclusive ownership changes. With a counted harmless effect, terminate between start and result. Reopen with the valid prefix and outcome unknown; no automatic replay. A stale writer cannot append.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2; writer-handoff and crash contract before format freeze.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
