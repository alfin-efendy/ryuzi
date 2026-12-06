# C11: Characterize Peer and control protocols

ID: C11

Status: ready-for-agent

Milestone: M0

Families: F11

Seams: S1, S5

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Exchange a valid record, malformed record, scoped control reply and cancellation with a controlled peer.

- [ ] Record version/capability, framing, correlation and disconnect separately for each supported direction.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
