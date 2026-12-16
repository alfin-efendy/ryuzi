# P39: Use a local terminal or clipboard integration

ID: P39

Status: ready-for-agent

Milestone: M6

Families: F02, F13

Seams: S2, S5, S6

Requires gates: D0, M3

Predecessors: P03

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P03: Edit a draft and leave the terminal clean](18-edit-a-draft-and-leave-the-terminal-clean.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per operation, test opt-in/decline and actual host state using isolated terminal settings or synthetic clipboard content. Restore the fixture without changing unrelated settings/data.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C13](13-characterize-host-handoff.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P03](18-edit-a-draft-and-leave-the-terminal-clean.md); M3 and the applicable host.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: this slice is in the first release, whole. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
- 2026-12-16, built: a prompt holding a paste placeholder sends what was pasted in the recorded wrapper form, every paste is kept (two pastes, a deleted one, recall within the launch), and history writes `pastedContents` as recorded. Open, ordered at the measurement desk: what the journal holds for such a prompt and what a reopened Session sends and shows; today the journal keeps the placeholder's words.
