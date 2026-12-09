# P29: Discover a skill or prompt command after reload

ID: P29

Status: ready-for-agent

Milestone: M5

Families: F03, F10

Seams: S2, S5

Requires gates: D0, M3, M4

Predecessors: P28

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P28: Install and remove a project-owned plugin](42-install-and-remove-a-project-owned-plugin.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Add a fixture contribution with a colliding name and reload; compare origin, deterministic precedence and selection. A stale or disabled entry cannot still execute.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C03](03-characterize-command-and-mention-discovery.md), [C10](10-characterize-extension-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P28](42-install-and-remove-a-project-owned-plugin.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44): Ryuzi watches skill and command folders exactly as the comparator does, and `/reload-skills` reports as it does.
