# P22: Preview and apply a file change

ID: P22

Status: ready-for-agent

Milestone: M4

Families: F06, F08

Seams: S4

Requires gates: D0, M2

Predecessors: P21, P13

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P21: Read or search permitted files](35-read-or-search-permitted-files.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per edit/write operation, compare proposed target/diff and final disk bytes. A stale preview or denial leaves the file untouched; an unknown outcome is not replayed.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] Queued by [P27](41-inspect-and-change-the-effective-action-policy.md) on 2026-12-13 (wave 10 fix round; parity evidence `aee0dd99-94c1-454d-9b45-46b9230430c2`, which checked `c281ae5`, cases ad-default2 and ad-session). The Write and Update rows, and the previews of a file change. The comparator draws a Write prompt's content preview, and after Yes 'Write(~\extraA\note.txt)', '⎿  Wrote 1 line to ~\extraA\note.txt' and the file's numbered lines ([add-dir-120x40-and-print](../../../fixtures/settings/add-dir-120x40-and-print.json), manualModeWriteDone). Ryuzi draws no preview, and '  Ran 1 call' after Yes. In ad-session's Turn of a Write, a Read, an Edit and a Bash call, Ryuzi keeps only '  Ran 1 shell command'. The comparator keeps the Write block, '  Read 1 file', and the 'Update(~\extraA\a.txt)' block with its diff. The Edit prompt there also lacks the diff preview. [P27-add-dir.json](../clearances/P27-add-dir.json) records it as `unverified.writePrompt`.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P21](35-read-or-search-permitted-files.md), [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
