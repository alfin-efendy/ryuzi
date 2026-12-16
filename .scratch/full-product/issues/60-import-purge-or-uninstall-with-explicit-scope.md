# P46: Import, purge or uninstall with explicit scope

ID: P46

Status: ready-for-agent

Milestone: M7

Families: F06, F15

Seams: S4, S6

Requires gates: D0

Predecessors: P14, P44

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P14: Continue a named Session, or keep it transient](28-continue-a-named-session-or-keep-it-transient.md); [P44: Install the independently named executable](58-install-the-independently-named-executable.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per operation, compare the preview and actual data retained/removed in two disposable profiles. Decline a destructive operation and observe no data changes.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C15](15-characterize-distribution-and-support.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P14](28-continue-a-named-session-or-keep-it-transient.md), [P44](58-install-the-independently-named-executable.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: this slice is in the first release for the import of settings from the comparator's profile only; purge and uninstall are deferred. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
