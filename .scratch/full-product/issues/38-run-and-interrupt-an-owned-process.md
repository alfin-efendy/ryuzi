# P24: Run and interrupt an owned process

ID: P24

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20, P13

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); [P13: Recover a Session without repeating an Action](27-recover-a-session-without-repeating-an-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 10 scope ([clearance](../clearances/P24.json)): the print fixture `bash-process-control-print.json`, the interactive `bash-process-control-120x40.json` and the cases of `bash-failures-print.json` and `bash-failures-120x40.json` that P20 leaves unclaimed. Narrowed as unverified there: the running rows' suffix and ctrl+b hint, ctrl+b and the task panel, the interactive notification turn and its rows, the exit dialog, the folded summary row, a timeout after output (the comparator moves the command to the background), `BASH_MAX_OUTPUT_LENGTH`, the other persisted-output forms, stream-json background turns, an interrupt while print mode waits, durations of a minute or more, simultaneous ends, and delivery item 2 (no fixture characterizes `CLAUDE_TMPDIR`).

## Delivery

- [ ] Start a harmless test child under the displayed scope; compare output, status and process cleanup on interrupt. Denial starts no process.
- [ ] The shell environment: whether Ryuzi offers a setting for the shell tool's own temporary directory, the comparator's `CLAUDE_TMPDIR` use, and if so its `RYUZI_` name, stated in this entry's clearance after the comparator's use is characterized ([ADR 0024](../../../docs/adr/0024-map-only-claude-code-tmpdir-to-ryuzi-tmpdir.md)).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md), [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
