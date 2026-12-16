# P45: Update or keep the last runnable version

ID: P45

Status: ready-for-agent

Milestone: M7

Families: F15

Seams: S6

Requires gates: D0

Predecessors: P44

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P44: Install the independently named executable](58-install-the-independently-named-executable.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Test an accepted artifact and a corrupt or interrupted replacement. Relaunch after each outcome; failed verification must leave the old executable usable.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C15](15-characterize-distribution-and-support.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P44](58-install-the-independently-named-executable.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: this slice is in the first release in a minimal form: no automatic updater; the executable is replaced by hand. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
