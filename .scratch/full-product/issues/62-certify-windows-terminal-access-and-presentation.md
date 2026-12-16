# P48: Certify Windows terminal access and presentation

ID: P48

Status: ready-for-agent

Milestone: M7

Families: F02, F03

Seams: S2

Requires gates: D0

Predecessors: P03, P04

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P03: Edit a draft and leave the terminal clean](18-edit-a-draft-and-leave-the-terminal-clean.md); [P04: Discover and dismiss a command or mention](19-discover-and-dismiss-a-command-or-mention.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Run accessible output, keyboard focus, themes and classic/fullscreen comparisons with fixed input and geometry. Distinguish a cell mismatch from an accepted identity difference.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C03](03-characterize-command-and-mention-discovery.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P03](18-edit-a-draft-and-leave-the-terminal-clean.md), [P04](19-discover-and-dismiss-a-command-or-mention.md); completed features under test, real terminal.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: this slice is in the first release, whole. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
