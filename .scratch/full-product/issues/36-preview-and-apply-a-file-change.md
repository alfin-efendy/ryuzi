# P22: Preview and apply a file change

ID: P22

Status: ready-for-agent

Milestone: M4

Families: F06, F08

Seams: S4

Requires gates: D0, M2

Predecessors: P21, P13

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P21: Read or search permitted files](35-read-or-search-permitted-files.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P21 and P13 are integrated at 0337d40c77f0315127c6b93f08745a56d4a18186, on `main` at 83ec7f1, which this cycle builds on. Wave 10's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P22.json](../clearances/P22.json) (the remaining Edit and Write cases in print mode), [P22-interactive-previews.json](../clearances/P22-interactive-previews.json) (the interactive Edit and Write prompts, their previews and the rows after Yes and No), [P22-edit-failures.json](../clearances/P22-edit-failures.json) (the Edit failures and previews of write-over-and-edit-failures, without its Write over an unread file, which is P20's) and [P22-stale-and-unknown.json](../clearances/P22-stale-and-unknown.json) (Delivery box 1: a stale preview, a denial and an unknown outcome). Every other P22 entry stays blocked on its own clearance.

## Delivery

- [ ] Per edit/write operation, compare proposed target/diff and final disk bytes. A stale preview or denial leaves the file untouched; an unknown outcome is not replayed.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P21](35-read-or-search-permitted-files.md), [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
