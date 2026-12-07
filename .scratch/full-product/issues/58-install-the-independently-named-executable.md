# P44: Install the independently named executable

ID: P44

Status: ready-for-human

Milestone: M7

Families: F01, F15

Seams: S1, S6

Requires gates: D0

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Install from the project-owned distribution channel, verify the artifact and invoke local help from a clean shell. The executable works without another assistant's installation or profile.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C15](15-characterize-distribution-and-support.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: Prior applicable gates; disposable OS install target.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
