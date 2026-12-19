---
id: f01-cli-and-print/22
type: story
title: "Print reports local plugin startup in stream-json"
status: ready-for-agent
blocked_by: []
covers: [R38]
areas: [stream/extension-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Print reports local plugin startup in stream-json

## Outcome

A script can observe local plugin installation starting and finishing (R38). Demo path: compare a run with `RYUZI_SYNC_PLUGIN_INSTALL=1` and an empty registry with the same run without the variable.

## Why

In chunk-jweyq8hm.js `rc?.({status:"started"})` precedes the installer. The cleanup writes `rc?.({status:"completed"})`. An empty local configuration exercises the writer without fetching a marketplace. D32 distinguishes this from vendor account sync.

## Interfaces

Consumes local plugin startup, the existing task list tools and `apps/cli/src/adapters/input/print/records.rs`. Use the recorded startup boundaries. This ticket produces no control request or peer interface.

## Acceptance criteria

- [ ] AC1 Record first in tests/fixtures/print/stream-json-plugin-install.json. Use a fresh empty plugin registry, no configured marketplace and the same mock reply. Compare `CLAUDE_CODE_SYNC_PLUGIN_INSTALL=1`, the variable unset and the variable set with `--bare`. Keep every record from process start through EOF, stderr and exit status. Verify: check the three cases in the file.
- [ ] AC2 In `apps/cli/tests/stream_json.rs` replay AC1 with `RYUZI_SYNC_PLUGIN_INSTALL` (ADR 0004). Compare `system/plugin_install` count and order relative to `system/init` and `result`, including `status`, optional `name` and `error`, Session id, UUID and all other recorded fields. Match each case that emits records. Where the fixture has none, assert absence. Never start a fetch to produce a notice. Verify: run `./tools/test/test.ps1 --test stream_json`.
- [ ] AC3 In the same fixture record a local task creation followed by a Turn without TaskUpdate and a control with an explicit TaskUpdate. Use the calls in `apps/cli/tests/tool_loop/tasks.rs::task_changes_and_journal_replay_in_print`. Read through EOF. Compare `system/task_list_statuses` in `apps/cli/tests/stream_json.rs`. If present, match the recorded task ids, statuses and position. If absent, assert absence for those cases and leave any unobserved automatic change in the gap. Verify: run `./tools/test/test.ps1 --test stream_json`.
- [ ] AC4 Run `./tools/test/test.ps1 --test stream_json` and `./tools/test/test.ps1 --test tool_loop task_changes_and_journal_replay_in_print`. Keep R38 `partial` in `../ledger.md` with fixture and tests as proof. Retain the named dependencies there and any unrecorded cases. Verify: run `make docs-index` and `make docs-check`.

## Test seam

Use the executable at AS1 with a fresh profile, piped stdin, separate stdout and stderr, and the loopback mock Provider. This ticket records the comparator. Follow the stock probe harness in `TASK-HEADER.md` for Claude Code 2.1.337. Use a dummy key and no sign-in. Keep raw captures outside the repository.

Use the fixture fields of `tests/fixtures/extensions/stop-hook-print.json`. Keep the build, evidence ID, conditions, argv, normalizations and coverage. Record stream-json with `-p --output-format stream-json --verbose`. Preserve record order, key order, types, values and omissions. Mask changing paths, identifiers and times consistently across records. Report the case file, command and build pin.

## Scope

Owns the local startup records and the task list comparison.
Out of scope: installation (F10). R38 keeps these comparisons open until the named tickets land.

- `elicitation_complete` needs f11-peer-and-control-protocols/13 (D30).
- `control_request_progress` needs f11-peer-and-control-protocols/02 and f11-peer-and-control-protocols/41 (D31).
- Compare the absence of `scheduled_task_fire` after f12-background-and-delegated-work/33 and f12-background-and-delegated-work/34 (D33).
- `peer_message_hold` needs f12-background-and-delegated-work/10 for local Sessions (D34).

D35 and D36 defer `tool_host_result` and all eleven plugin UI records.

## Hints (may be stale)

In chunk-jweyq8hm.js:100 `Wee` builds `subtype:"plugin_install",status:e.status`. Line 141 calls `rc?.({status:"started"})` and checks `U.outputFormat==="stream-json"` and `!to()`. In chunk-71qygjwr.js:10 `to` checks `CLAUDE_CODE_SIMPLE` and `--bare`. In chunk-ct0ywn12.js:6 `task_list_statuses` describes automatic changes. A schema alone supplies no evidence of output (D37).

In chunk-jweyq8hm.js:84 the UI channel serves `ui_toast`, `ui_status`, `ui_log`, `ui_audio`, `ui_focus`, `ui_invalidate`, `ui_panes`, `ui_placed` and `ui_scroll`. Line 141 checks `PE()` for `ui_notify` and `ui_notify_cancel`, including cancellation without a key.

## Open questions

None.
