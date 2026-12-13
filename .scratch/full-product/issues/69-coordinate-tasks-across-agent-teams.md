# P55: Coordinate Tasks across agent teams

ID: P55

Status: needs-triage

Milestone: M6

Families: F06, F08, F12

Seams: S2, S3, S4, S5

Requires gates: D0, M3

Predecessors: P35, P36

Clearance: pending

Integrated: pending

Blocked by: [P35](49-delegate-a-bounded-subtask.md), [P36](50-detach-and-reattach-to-one-owner.md) and accepted comparator contracts for each mode under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

Have a lead and two teammates coordinate one shared Task in an isolated Workspace. Measure availability before promising any team command or tool.

- [ ] Characterize team creation, teammate names, membership, directed messages and shutdown. Distinguish team tools from standalone delegation and a Session’s TodoWrite list.
- [ ] Race two claims for one item and check ownership, status updates, result delivery and visibility from an unrelated team. Reject an unknown recipient and prevent cross-team history or permission transfer.
- [ ] Disconnect an Observer while approval is pending, reattach and deny it. Stop one teammate and then remove the team. Verify no duplicate Task or unattended effect and preserve unrelated Sessions and files.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md), [C12](12-characterize-background-task-ownership.md). Compare at the [approved seams](../spec.md#testing-decisions-acceptance-seams) and record remaining gaps in the [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-13. Initial scope from the rewrite request and a static reading of the 2.1.337 reference. Verify the tool surface, inputs and negative paths with project-owned fixtures before clearance.
