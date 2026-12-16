# P40: Use an optional browser, mobile or voice capability

ID: P40

Status: ready-for-human

Milestone: M6

Families: F13

Seams: S5, S6

Requires gates: D0, M3

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per capability, compare permission denied vs an actual authorized handoff/input. No activation or data sent to an unintended receiver.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C13](13-characterize-host-handoff.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3; consenting test device/application and any required service.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: out of the first release: it depends on hosted capabilities of the comparator's vendor. The state stays ready-for-human.
- 2026-12-16, owner ruling, later the same day: not dropped but placed on the [roadmap](../../../plans/roadmap.md): this slice is delivered through Ryuzi's own self-hosted web app and mobile app, after the first release. Nothing is cleared for work until that host has its design.
