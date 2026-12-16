# C14: Characterize Hosted capabilities

ID: C14

Status: ready-for-human

Milestone: M0

Families: F14

Seams: S6

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none for D0, which is [Approved](../../../plans/README.md). Positive cases need an approved account, an equivalent service and test data (see Measurement).

## Measurement

Separate offline/account-gated visibility from one authorized service operation.

- [ ] Require approved test data, account, equivalent service and capability. Record permission, quota and unavailable states; no fabricated positive result.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: out of the first release: it depends on hosted capabilities of the comparator's vendor. The state stays ready-for-human.
- 2026-12-16, owner ruling, later the same day: not dropped but placed on the [roadmap](../../../plans/roadmap.md): the measurement of hosted capabilities serves Ryuzi's own self-hosted web app and mobile app, after the first release. Nothing is cleared for work until that host has its design.
