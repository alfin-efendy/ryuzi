# P16: Build context from the permitted workspace

ID: P16

Status: ready-for-agent

Milestone: M3

Families: F07, F09

Seams: S1, S3, S4

Requires gates: D0, M1, M2

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Vary the working root, added directory, prompt source and attachment one at a time. Inspect the request at its destination; only eligible `AGENTS.md` instructions are read as project instructions.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C07](07-characterize-workspace-context.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
