# P37: Observe, stop and remove owned background work

ID: P37

Status: ready-for-agent

Milestone: M6

Families: F12

Seams: S4, S5

Requires gates: D0, M3

Predecessors: P36

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P36: Detach and reattach to one owner](50-detach-and-reattach-to-one-owner.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per lifecycle command, exercise listing/logs, explicit stop, respawn and removal on a disposable worktree. Distinguish a gap in retained output from a complete replay. Remove only owned resources.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C12](12-characterize-background-task-ownership.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P36](50-detach-and-reattach-to-one-owner.md); expired-cursor contract for log replay.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
