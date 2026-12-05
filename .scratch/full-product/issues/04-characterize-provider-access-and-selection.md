# C04: Characterize Provider access and selection

ID: C04

Status: ready-for-agent

Milestone: M0

Families: F04

Seams: S3, S6

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: [D0 approval](../../../plans/README.md).

## Measurement

Compare access status, cancelled login and model discovery in empty vs populated Sessions.

- [ ] Record access vs selection separately. Mark multi-provider differences against the [parity decision](../../../docs/adr/0001-parity-contract.md); never submit a real key to a fixture.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
