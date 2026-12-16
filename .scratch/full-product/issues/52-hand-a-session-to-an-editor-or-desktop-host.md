# P38: Hand a Session to an editor or desktop host

ID: P38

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

- [ ] Per host, compare the intended receiver, payload and return path. An absent host or cancelled handoff causes no transfer.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C13](13-characterize-host-handoff.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3; authorized host, plus [P34](48-drive-a-turn-from-a-programmatic-client.md) when using its protocol.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: deferred past the first release: it depends on host services of the comparator's vendor that Ryuzi does not have. The state stays ready-for-human; no work starts without a new word from the owner.
- 2026-12-16, owner ruling, later the same day: not dropped but placed on the [roadmap](../../../plans/roadmap.md): this slice is delivered through Ryuzi's own desktop app and editor extension, after the first release. Nothing is cleared for work until that host has its design.
