# P52: Collect answers with AskUserQuestion

ID: P52

Status: needs-triage

Milestone: M4

Families: F02, F05, F08

Seams: S1, S2, S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [P20](34-approve-or-deny-a-particular-action.md) and accepted comparator contracts for each mode under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

Let the user answer a question during a Turn. The response belongs to that call and cannot approve a separate Action.

- [ ] Compare one question, several questions, single and multiple choices and free text. Check navigation, edits, focus and the review step against the terminal fixture.
- [ ] Inspect the next request for the selected answers and the original tool-use ID. Cancel before submitting and interrupt while waiting. Neither may send an invented answer or deliver a late selection to a new Turn.
- [ ] Characterize malformed options and a pipe with no interactive input. Compare tool availability, refusal or result and exit behavior. Any control-client exchange also needs P34 and C11 evidence.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md). Compare at the [approved seams](../spec.md#testing-decisions-acceptance-seams) and record remaining gaps in the [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-13. Initial scope from the rewrite request and a static reading of the 2.1.337 reference. Verify the tool surface, inputs and negative paths with project-owned fixtures before clearance.
