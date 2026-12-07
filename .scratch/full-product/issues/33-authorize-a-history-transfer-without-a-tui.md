# P19: Authorize a history transfer without a TUI

ID: P19

Status: ready-for-agent

Milestone: M3

Families: F01, F04, F11

Seams: S1, S3, S5, S6

Requires gates: D0, M1, M2

Predecessors: P18

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P18: Read and write ordered stream records](32-read-and-write-ordered-stream-records.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] With history, target a different Provider via a noninteractive client. Without a valid scoped reply, fail without transfer. With one, only the next explicitly submitted prompt may send; reject stale consent.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C04](04-characterize-provider-access-and-selection.md), [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P18](32-read-and-write-ordered-stream-records.md); characterized consent channel/encoding.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
