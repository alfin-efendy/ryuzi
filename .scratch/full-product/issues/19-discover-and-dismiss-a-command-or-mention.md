# P04: Discover and dismiss a command or mention

ID: P04

Status: ready-for-agent

Milestone: M1

Families: F02, F03

Seams: S2

Requires gates: D0

Predecessors: P03

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P03: Edit a draft and leave the terminal clean](18-edit-a-draft-and-leave-the-terminal-clean.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Filter and invoke a supported alias/argument; dismissal restores the draft and focus. An unavailable command cannot be invoked through a stale selection.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C03](03-characterize-command-and-mention-discovery.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P03](18-edit-a-draft-and-leave-the-terminal-clean.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
