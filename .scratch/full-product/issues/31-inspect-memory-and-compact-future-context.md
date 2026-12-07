# P17: Inspect memory and compact future context

ID: P17

Status: ready-for-agent

Milestone: M3

Families: F06, F07

Seams: S3, S4

Requires gates: D0, M1, M2

Predecessors: P14, P16

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P14: Continue a named Session, or keep it transient](28-continue-a-named-session-or-keep-it-transient.md); [P16: Build context from the permitted workspace](30-build-context-from-the-permitted-workspace.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Compare the next request before/after compaction and after restart. Workspace files and transfer restrictions remain intact; another workspace's memory is absent.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C07](07-characterize-workspace-context.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P14](28-continue-a-named-session-or-keep-it-transient.md), [P16](30-build-context-from-the-permitted-workspace.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
