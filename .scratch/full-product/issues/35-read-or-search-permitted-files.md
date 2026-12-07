# P21: Read or search permitted files

ID: P21

Status: ready-for-agent

Milestone: M4

Families: F07, F08

Seams: S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per operation, compare results in an allowed root with a denied or missing target. Neither an indirect path nor tool output expands the allowed workspace.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C07](07-characterize-workspace-context.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
