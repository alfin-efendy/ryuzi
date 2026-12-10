# P13: Recover a Session without repeating an Action

ID: P13

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 9's six entries are cleared under owner delegation (2026-12-09) against C06's wave 5 and wave 8 fixtures and ADRs 0010, 0015 and 0027: [durable records](../clearances/P13.json), [reopen with the outcome unknown](../clearances/P13-reopen-unknown-outcome.json), [a torn last record](../clearances/P13-torn-record.json), [the exclusive writer](../clearances/P13-exclusive-writer.json), [Esc and reopen](../clearances/P13-esc-and-reopen.json) (its tool-call half; the held-stream half is unverified) and [the reopen paths](../clearances/P13-reopen-paths.json). The branch builds on P20 (`p20/w9-p20-tool-loop-approvals`), whose integration is pending with the owner.

## Delivery

- [ ] Define when a durable start/result is recorded and how exclusive ownership changes. With a counted harmless effect, terminate between start and result. Reopen with the valid prefix and outcome unknown; no automatic replay. A stale writer cannot append.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2; writer-handoff and crash contract before format freeze.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
