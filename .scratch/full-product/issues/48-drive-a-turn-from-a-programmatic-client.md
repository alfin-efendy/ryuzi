# P34: Drive a Turn from a programmatic client

ID: P34

Status: ready-for-agent

Milestone: M5

Families: F01, F08, F11

Seams: S1, S4, S5

Requires gates: D0, M3, M4

Predecessors: P18, P20

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P18: Read and write ordered stream records](32-read-and-write-ordered-stream-records.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Submit, receive streaming and permission events, reply with the wrong then correct correlation and disconnect. Compare public records and actual effects, not internal event names.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C08](08-characterize-action-authorization.md), [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P18](32-read-and-write-ordered-stream-records.md), [P20](34-approve-or-deny-a-particular-action.md); M3, M4.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
