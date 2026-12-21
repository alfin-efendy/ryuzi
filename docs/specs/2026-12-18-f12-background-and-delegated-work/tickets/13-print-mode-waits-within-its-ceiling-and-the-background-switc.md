---
id: f12-background-and-delegated-work/13
type: story
title: "Read finished Bash output and apply background switches"
status: ready-for-agent
blocked_by: []
covers: [R28, R33, R34]
areas: [background-switches]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Read finished Bash output and apply background switches

## Outcome

Demo path: Read a finished Bash Task’s output and compare print runs with automatic backgrounding on and off.

## Why

Print mode needs the background start result for Read. The Monitor ceiling already works. Spec: f12-background-and-delegated-work R28, R33, R34.

## Interfaces

Consumes (exists at this ticket's base):
- Bash Tasks, notification Turns, Read and the PostToolUse dispatcher (existing).
Produces (exact, because later tickets and the ledger build on it):
- `The boolean switch RYUZI_AUTO_BACKGROUND_TASKS, read by print mode from the environment`

## Acceptance criteria

- [ ] AC1 Replay bs-read-ended with its Bash PostToolUse hook and Read PreToolUse path substitution. Dispatch the existing hook once at background start. Compare the exact response keys, output path, numbered Read result including the exit marker, three Provider requests and stream order. Verify: extend background_task_read_print in `apps/cli/tests/tool_loop.rs` against `background-task-read-print.json` cases[1].expect.hooks.note.tool_response_keys, toolResults[1].content, providerRequests and stdout.
- [ ] AC2 Given the ceiling cases in `bg-wait-ceiling-print.json`, keep `ceiling` stopping the recorded Monitor and `bashWithCeiling` completing Bash. Pin `RYUZI_PRINT_BG_WAIT_CEILING_MS` in `background_ceiling`. Unset, `abc` and `-1` use 600000 ms, zero means unlimited and `3000` means 3000 ms. For `1.5` use 1 ms. The reference calls `k_` before its finite check. Verify: unit cases against `chunk-71qygjwr.js` (DRl and decimal parseInt), `chunk-reem340j.js` (ct) and `chunk-2ehfnc4p.js` (wuo). Retain `print_background_monitor_ceiling` and `print_background_bash_deadline`.
- [ ] AC3 Set CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1 and request Bash with run_in_background true. Match offered keys, call result and stream events. Verify: AS3 mock replay of `bg-switch-disable-print.json`.
- [ ] AC4 Set CLAUDE_AUTO_BACKGROUND_TASKS=1. Keep a foreground Bash command running past 120000 ms (`chunk-jxetey4p.js` autoBackgroundMs). Match transition time, result and stream records. Verify: AS3 with a real wait against `bg-switch-auto-print.json`. Set case timeout above 130 seconds and beyond command completion.
- [ ] AC5 Given `RYUZI_BG_TASKS_REPORT_RUNNING` unset, set to `1` and set to `0`, then the requests that follow a background start carry what the three runs of a new recording tests/fixtures/background/bg-switch-report-running-print.json show (the reference reads the variable as unset, true and false: `chunk-f1eyh2mj.js`, `Mvn` and `e2i`). Verify: an AS3 test with the mock Provider.
- [ ] AC6 Given `RYUZI_DISABLE_QUIET_BACKGROUND_WAIT=1` and a run that waits for a background command after its last Turn, then the requests, the notification Turns and the stream records are those of a new recording tests/fixtures/background/bg-switch-quiet-wait-print.json (source: `chunk-jweyq8hm.js`). Verify: an AS3 test with the mock Provider.
- [ ] AC7 Leave delivered R33 unchanged. Close R28 with the replay if the existing F10 hook suffices. Otherwise keep the missing F10 behaviour explicit and R28 partial. Keep R34 partial for RYUZI_DISABLE_BG_SHELL_PRESSURE_REAP and RYUZI_DISABLE_BG_EXIT_HANDOFF and any missing F01 records. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use AS3 with the mock Provider. Compare Task id, output location, running state and completion in messages. For real shell or hook execution follow TASK-HEADER.md. Mark the case and extraction command for the authorized outside-sandbox run. Never leave the sandbox yourself.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-switches.
Touches shared: Bash start result and print wait.
Out of scope: new hook machinery (F10), record shapes (F01) and the two unmeasured switches.

## Hints (may be stale)

Variable names. The reference reads `CLAUDE_CODE_<X>` and `CLAUDE_<X>`. Ryuzi reads `RYUZI_<X>` and never `CLAUDE_*` (ADR 0004). A recording sets the reference's name, and Ryuzi's test sets the Ryuzi name:

| Reference | Ryuzi |
|---|---|
| `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` | `RYUZI_PRINT_BG_WAIT_CEILING_MS` |
| `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS` | `RYUZI_DISABLE_BACKGROUND_TASKS` |
| `CLAUDE_AUTO_BACKGROUND_TASKS` | `RYUZI_AUTO_BACKGROUND_TASKS` |
| `CLAUDE_CODE_BG_TASKS_REPORT_RUNNING` | `RYUZI_BG_TASKS_REPORT_RUNNING` |
| `CLAUDE_CODE_DISABLE_QUIET_BACKGROUND_WAIT` | `RYUZI_DISABLE_QUIET_BACKGROUND_WAIT` |

Mark parser edge cases read from source and not measured. Use case env for each switch. Compare each enabled run to the same script with the switch absent.

## Open questions

None.
