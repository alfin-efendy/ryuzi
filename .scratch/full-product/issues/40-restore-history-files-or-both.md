# P26: Restore history, files or both

ID: P26

Status: ready-for-agent

Milestone: M4

Families: F06, F08

Seams: S4

Requires gates: D0, M2, M3

Predecessors: P22

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P22: Preview and apply a file change](36-preview-and-apply-a-file-change.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Preview affected scope, restore each supported combination in a disposable workspace, then reopen. A cancel changes neither files nor history.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, [P22](36-preview-and-apply-a-file-change.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
