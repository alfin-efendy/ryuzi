# P20: Approve or deny a particular Action

ID: P20

Status: ready-for-agent

Milestone: M4

Families: F05, F08, F09

Seams: S1, S2, S3, S4

Requires gates: D0, M2

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Present a harmless fixture Action, change its target while pending, then deny it. The changed Action needs its own approval; compare actual effect and correlated result.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0041](../../../docs/adr/0041-ask-and-approve-plans-without-the-hosted-check-or-auto-mode.md) (D39) fixes interactive plan mode. P20 clears it against `plan-mode-120x40.json`, masking the base-URL notice, the auto-mode choice and what follows it.
