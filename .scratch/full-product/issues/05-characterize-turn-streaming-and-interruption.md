# C05: Characterize Turn streaming and interruption

ID: C05

Status: ready-for-agent

Milestone: M0

Families: F05

Seams: S2, S3

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: [D0 approval](../../../plans/README.md).

## Measurement

Observe a partial Turn, interrupt it, then submit another.

- [ ] Capture timing/order, terminal outcome, usage and late events with a controlled source. If output cannot be controlled, it is not a golden stream.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
