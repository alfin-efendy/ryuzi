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
- [ ] Queued by [P27](41-inspect-and-change-the-effective-action-policy.md) on 2026-12-13 (wave 10 records, from its spec review of `717acb9`). Two implementations of one rule. P27's `270c194` adds an unread-file refusal before the permission check in `Actions::check` (src/application/tools.rs, constant UNREAD): the Session never read the file, a Read of it would need approval, and no deny rule matches; the result is '<tool_use_error>File has not been read yet. Read it first before writing to it.</tool_use_error>' and the call is not listed in permission_denials ([P27-add-dir.json](../clearances/P27-add-dir.json) conditions; its checks are the implementer's own, `c4a0146d-4732-4f67-92f4-7cbbbecc0d03` and `fa23514c-4c3a-4abd-aa93-1e613cf23625`). Branch `p22/w10-p22-edit-write-remainder` (commits a26ce73 and 0a1d16e) implements the same rule separately (NOT_READ, unread_refused, deny rules first). Keep one implementation when both are on main. Separately, edit-write-remaining-print.json (C08) shows the comparator in acceptEdits running an unread Edit of a workspace file, which Ryuzi's Edit run arm still refuses ('File has not been read yet'); that difference is older than P27, no P27 clearance claims it, and P22's branch addresses it.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P21](35-read-or-search-permitted-files.md), [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
