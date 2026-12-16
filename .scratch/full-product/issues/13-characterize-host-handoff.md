# C13: Characterize Host handoff

ID: C13

Status: ready-for-human

Milestone: M0

Families: F13

Seams: S5, S6

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none for D0, which is [Approved](../../../plans/README.md). Positive cases need a real host, device or authorized environment (see Measurement).

## Measurement

For each host entry, try a missing dependency and a consenting, controlled receiver.

- [ ] Observe the actual receiver and return/cancel state. A missing device, application or authorized environment blocks its positive case.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: deferred past the first release: it depends on host services of the comparator's vendor that Ryuzi does not have. The state stays ready-for-human; no work starts without a new word from the owner.
- 2026-12-16, owner ruling, later the same day: not dropped but placed on the [roadmap](../../../plans/roadmap.md): the measurement of host handoff serves Ryuzi's own desktop app and editor extension, after the first release. Nothing is cleared for work until that host has its design.
