# C15: Characterize Distribution and support

ID: C15

Status: ready-for-human

Milestone: M0

Families: F15

Seams: S6

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none for D0, which is [Approved](../../../plans/README.md). Positive cases need a disposable install target and the comparator's distribution channel.

## Measurement

Exercise one clean install, failed update and scoped data operation in a disposable install target.

- [ ] Compare runnable version, target paths and retained data. No installation changes to the developer's working profile.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: distribution and support are measured only as far as the minimal forms ruled on this date need: one Windows executable fetched by hand, no automatic updater, import of settings only, a small diagnosis command. The state stays ready-for-human.
