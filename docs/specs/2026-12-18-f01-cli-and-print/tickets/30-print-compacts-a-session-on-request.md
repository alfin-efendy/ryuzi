---
id: f01-cli-and-print/30
type: story
title: "Print mode runs /compact on a Session"
status: ready-for-agent
blocked_by: [28]
covers: [R31, R35, R52]
areas: [print/compact-command]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: Print mode runs /compact on a Session

## Outcome

`ryuzi --resume <id> -p "/compact"` summarizes the Session, writes the recorded records, and prints the error when it fails. Demo path: compact a resumed Session in print mode and resume it again. The next request carries the summary in place of the earlier Turns.

## Why

Two recorded cases of R31 and one of R35 wait for this command: the two `status` records of a `/compact` prompt, and the summary after it. The changelog of 2.1.341 says "Fixed `claude -p` printing a blank line, instead of the error, when a built-in command such as `/compact` fails". Ryuzi sends `/compact` as a prompt today. Spec: f01-cli-and-print R31, R35, R52.

## Interfaces

Consumes (exists at this ticket's base):
- `one table that says for each built-in command how print mode answers it: runs, opens a panel, or is not available` (from 28)
- The shell's `/compact`, and the automatic compaction of print mode with its `compact_boundary` and summary records (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with each output format, when `/compact` runs on a resumed Session with two Turns, with instructions after the command, with `--replay-user-messages`, in a new Session with too little to compact, with a Provider that answers 400, and with a summary that is interrupted, then stdout, stderr, the exit status, the records and the requests are recorded. Verify: the new fixture tests/fixtures/print/compact-command.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the first case, then stream-json writes the two `status` records before `system/init` as `tests/fixtures/print/stream-json-status-and-notification.json` and the new fixture record them, then the boundary and the summary's user record. Verify: a test at the executable seam compares the records.
- [ ] AC3 Given the failing cases, then text output prints the error and not a blank line, json output carries it in the recorded member, `compact_error` holds it in stream-json, and the exit status is the recorded one. Verify: a test at the executable seam for each output format.
- [ ] AC4 Given a compaction that succeeded, when the Session is resumed, then the next request carries the summary and not the earlier Turns. Given one that failed, then it carries the earlier Turns. Verify: a test reads the mock's log.
- [ ] AC5 Given a Session whose history came from another Provider, then `/compact` refuses before any request (ADR 0010, ADR 0075). Verify: a test with two mock Providers.
- [ ] AC6 The ledger rows of R31, R35 and R52 cite the new fixture and tests and lose these cases from their gaps. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider.

## Scope

Owns: print/compact-command.
Touches shared: the compaction of F07, which this ticket only starts.
Out of scope: when a conversation compacts itself (f07-context-and-memory/39), the shell's messages (f07-context-and-memory/23), and the `status` record after a mode change by control request (f11-peer-and-control-protocols/34).

## Open questions

None.
