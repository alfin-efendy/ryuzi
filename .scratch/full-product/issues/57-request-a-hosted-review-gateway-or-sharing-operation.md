# P43: Request a hosted review, gateway or sharing operation

ID: P43

Status: ready-for-human

Milestone: M6

Families: F14

Seams: S6

Requires gates: D0, M3

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per operation, submit a non-sensitive fixture only to its approved recipient, observe its real result and denial/cancel path. A missing backend leaves the positive case blocked.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C14](14-characterize-hosted-capabilities.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3; authorized equivalent and explicit data scope.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: out of the first release: it depends on hosted capabilities of the comparator's vendor. The state stays ready-for-human.
- 2026-12-16, owner ruling, later the same day: not dropped but placed on the [roadmap](../../../plans/roadmap.md): this slice is delivered through Ryuzi's own self-hosted web app, after the first release. Nothing is cleared for work until that host has its design.
