# C10: Characterize Extension lifecycle

ID: C10

Status: ready-for-agent

Milestone: M0

Families: F10

Seams: S5

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Discover a project-owned contribution, activate it, fail its hook, then remove it.

- [ ] Compare registration, activation, errors and cleanup, including built-ins still available after failure.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
