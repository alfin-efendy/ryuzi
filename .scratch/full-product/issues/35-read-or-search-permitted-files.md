# P21: Read or search permitted files

ID: P21

Status: ready-for-agent

Milestone: M4

Families: F07, F08

Seams: S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P20 passed its checks on p20/w9-p20-tool-loop-approvals (evidence e20af053-5856-47e6-981e-a18ebb91feaa), which this cycle builds on; its integration is pending with the owner. Wave 9's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P21.json](../clearances/P21.json) (Read in print mode and the Read rows of the transcript), [P21-grep.json](../clearances/P21-grep.json) (Grep), [P21-glob.json](../clearances/P21-glob.json) (Glob), [P21-workspace-boundary.json](../clearances/P21-workspace-boundary.json) (a read outside the workspace, `--add-dir`, `permissions.additionalDirectories` and the Read rule forms, print mode) and [P21-read-prompt.json](../clearances/P21-read-prompt.json) (the interactive Read prompt). Every other P21 entry stays blocked on its own clearance.

## Delivery

- [ ] Per operation, compare results in an allowed root with a denied or missing target. Neither an indirect path nor tool output expands the allowed workspace.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C07](07-characterize-workspace-context.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
