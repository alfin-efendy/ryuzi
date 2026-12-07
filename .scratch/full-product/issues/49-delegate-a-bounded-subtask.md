# P35: Delegate a bounded subtask

ID: P35

Status: ready-for-agent

Milestone: M6

Families: F05, F08, F12

Seams: S2, S3, S4, S5

Requires gates: D0, M3

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Assign a child its scope and stop it. No wider tool grant or different Provider can receive inherited context; Task output is not automatically inserted into history.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md), [C12](12-characterize-background-task-ownership.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, [P20](34-approve-or-deny-a-particular-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
