---
id: f01-cli-and-print/35
type: story
title: "Denials by rule, hook and mode and a hook's progress are compared in stream-json"
status: ready-for-agent
blocked_by: []
covers: [R26, R33]
areas: [stream/denials-and-progress]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: Denials by rule, hook and mode and a hook's progress are compared in stream-json

## Outcome

A script that reads stream-json gets the recorded record for every kind of denial and for a hook that reports progress. Demo path: run stream-json print with a deny rule for `Bash(rm:*)` and compare the records with the fixture.

## Why

R33 is compared for one Bash call in default mode only. R26 has no recording of the members of `hook_progress`, and Ryuzi writes that record without a comparison. Spec: f01-cli-and-print R26, R33.

## Interfaces

Consumes (exists at this ticket's base):
- `system/permission_denied`, `permission_denials` in the result, and the hook records (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with stream-json output, when a call is denied by a deny rule, by a PreToolUse hook, by `dontAsk`, by plan mode, and by default mode for Write, WebFetch and a tool of a tool server, and when a sub-agent's call is denied, then every record of the run is recorded with its keys in order. Verify: the new fixture tests/fixtures/print/stream-json-denials.json exists, names the reference build, and `make docs-check` accepts it. The hook case starts a shell, so it is marked as the header asks and run by whoever owns the harness.
- [ ] AC2 Given `--include-hook-events` and a command hook that prints two lines one second apart, then the `hook_started`, `hook_progress` and `hook_response` records with their members and their number are recorded in tests/fixtures/print/stream-json-hook-progress.json. Verify: the fixture exists, and `make docs-check` accepts it.
- [ ] AC3 Given each case of AC1, then Ryuzi's records, `decision_reason` texts and `permission_denials` equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given the hook of AC2, then Ryuzi's records have the recorded members. The number of `hook_progress` records depends on time, so the test compares the first and the last one. Verify: a test at the executable seam.
- [ ] AC5 The ledger rows of R26 and R33 cite the fixtures and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider and the mock tool server `tools/mcp-peer`.

## Scope

Owns: stream/denials-and-progress.
Touches shared: none.
Out of scope: who may approve a call (F08, F09), and auto mode (R39).

## Open questions

None.
