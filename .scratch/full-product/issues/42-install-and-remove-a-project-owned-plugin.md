# P28: Install and remove a project-owned plugin

ID: P28

Status: ready-for-agent

Milestone: M5

Families: F10

Seams: S5

Requires gates: D0, M3, M4

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per lifecycle operation, validate provenance/compatibility, discover without execution, enable and remove in an isolated registry. Invalid manifests and failed updates leave unrelated commands usable.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C10](10-characterize-extension-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, M4.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44) fixes the plugin and marketplace vocabulary. Manifests and marketplace files keep the comparator's schema and naming under `.ryuzi-plugin/` and Ryuzi's profile. `/plugin` contacts no vendor-hosted marketplace and installs no official one, and a marketplace the user adds is fetched when the comparator would fetch it.
