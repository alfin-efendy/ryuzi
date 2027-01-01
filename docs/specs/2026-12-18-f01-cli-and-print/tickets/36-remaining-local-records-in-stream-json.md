---
id: f01-cli-and-print/36
type: story
title: "Changed commands, sub-agents' commands and held peer messages write their records"
status: ready-for-agent
blocked_by: []
covers: [R32, R37, R38]
areas: [stream/local-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: Changed commands, sub-agents' commands and held peer messages write their records

## Outcome

A program that reads stream-json hears of a changed command list, of the background commands of a background sub-agent and of a peer's message that waits. Demo path: start a stream-json run with stream-json input, add a skill folder while it runs, send a second user record and read `system/commands_changed`.

## Why

Three rows have gaps that waited for tickets which are done. R32: the records of the commands that a background sub-agent starts are absent. R37: nothing writes `commands_changed` and `session_metadata`. R38: `peer_message_hold` and the comparison of a scheduled prompt waited for f12-background-and-delegated-work/10, 33 and 34. Spec: f01-cli-and-print R32, R37, R38.

Static reading of the reference, which the recording confirms or corrects: `commands_changed` carries `commands`, the whole list, and is written only when the list differs from the last one written (chunk-jweyq8hm.js). `session_metadata` carries a changed Model, goal or list of artifacts (chunk-3c7cc3zk.js). The artifacts are hosted (R39).

## Interfaces

Consumes (exists at this ticket's base):
- The reload of skills during a Session, background sub-agents in print mode (ADR 0091), messages of other Sessions, and scheduled prompts in print mode (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with stream-json input and output, when a skill is added and removed during the run, when a goal is set, when a background sub-agent starts a background command that ends and one that is stopped, when a message of another Session waits for an answer, when a scheduled prompt fires, when the run starts with `CLAUDE_CODE_SYNC_PLUGIN_INSTALL=1`, and when `disableAllHooks` is set, then every record is recorded with its keys in order. Verify: the new fixture tests/fixtures/print/stream-json-local-records.json exists, names the reference build, and `make docs-check` accepts it. A case that needs a shell is marked as the header asks, and one that the harness cannot make is named in `coverage`.
- [ ] AC2 Given a changed command list, then one `commands_changed` record with the recorded members is written, and a reload that changes nothing writes none. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given a background sub-agent's own commands, then their `task_started`, `task_updated` and `task_notification` records are written with the recorded owner members. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given a peer's message that waits, then `peer_message_hold` is written as recorded. Given a scheduled prompt that fires, then no `scheduled_task_fire` record stands in the stream. Verify: a test for each.
- [ ] AC5 With `--input-format stream-json`, `session_state_changed`, `session_title_changed`, `plugin_install` and the `ui_invalidate` of `disableAllHooks` are written or absent as the last two cases of AC1 and its first one show. Verify: a test at the executable seam compares these three cases.
- [ ] AC6 The ledger rows of R32, R37 and R38 cite the fixture and tests, and their gaps name what is left: `agents_killed`, which no print run reaches, `control_request_progress` (f11-peer-and-control-protocols/41), and the host records. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider.

## Scope

Owns: stream/local-records.
Touches shared: none.
Out of scope: the control protocol (F11), and `local_command` (29).

## Open questions

None.
