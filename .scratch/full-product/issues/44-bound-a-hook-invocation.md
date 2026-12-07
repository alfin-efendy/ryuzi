# P30: Bound a hook invocation

ID: P30

Status: ready-for-agent

Milestone: M5

Families: F08, F10

Seams: S4, S5

Requires gates: D0, M3, M4

Predecessors: P28

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P28: Install and remove a project-owned plugin](42-install-and-remove-a-project-owned-plugin.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Trigger an allowed hook, then time out or fail a second one. Preserve typed results, report the failure and clean up; a hook cannot approve an Action.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C08](08-characterize-action-authorization.md), [C10](10-characterize-extension-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P28](42-install-and-remove-a-project-owned-plugin.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
