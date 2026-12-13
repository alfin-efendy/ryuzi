# P54: Run and stop a bounded Workflow

ID: P54

Status: needs-triage

Milestone: M6

Families: F05, F08, F12

Seams: S1, S2, S3, S4, S5

Requires gates: D0, M3

Predecessors: P35

Clearance: pending

Integrated: pending

Blocked by: [P35](49-delegate-a-bounded-subtask.md) and accepted comparator contracts for each mode under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

Use a project-owned Workflow with controlled inputs and observe its child Tasks through completion, refusal and cancellation.

- [ ] Characterize availability, named workflows and arguments, a missing name, invalid input and the named-only restriction. Measure any supported inline form separately.
- [ ] Run a two-step fixture and compare approval, ordered progress, child scope, result and failure propagation. Check the actual recipients and effects. A child cannot expand the approved scope.
- [ ] Interrupt a waiting step and a running step. Verify one terminal result, no later step or duplicate effect and cleanup of owned resources. Detach and reattach require P36. Hosted execution needs separate evidence.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md), [C12](12-characterize-background-task-ownership.md). Compare at the [approved seams](../spec.md#testing-decisions-acceptance-seams) and record remaining gaps in the [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-13. Initial scope from the rewrite request and a static reading of the 2.1.337 reference. Verify the tool surface, inputs and negative paths with project-owned fixtures before clearance.
