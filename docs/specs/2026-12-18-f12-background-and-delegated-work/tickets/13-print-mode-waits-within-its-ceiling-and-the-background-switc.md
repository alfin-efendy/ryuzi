---
id: f12-background-and-delegated-work/13
type: story
title: "Print mode waits within its ceiling and the background switches apply"
status: ready-for-agent
blocked_by: []
covers: [R28, R33, R34]
areas: [background-switches]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Print mode waits within its ceiling and the background switches apply

## Outcome

R28, R33 and four of the six switches of R34 hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run print mode with `RYUZI_PRINT_BG_WAIT_CEILING_MS=3000` and a background command that sleeps 30 seconds, and read the stderr line and the stopped task.

## Why

The open work of R28, R33 and R34. Spec: f12-background-and-delegated-work R28, R33, R34.

Variable names. The reference reads `CLAUDE_CODE_<X>` and `CLAUDE_<X>`. Ryuzi reads `RYUZI_<X>` and never `CLAUDE_*` (ADR 0004). A recording sets the reference's name, and Ryuzi's test sets the Ryuzi name:

| Reference | Ryuzi |
|---|---|
| `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` | `RYUZI_PRINT_BG_WAIT_CEILING_MS` |
| `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS` | `RYUZI_DISABLE_BACKGROUND_TASKS` |
| `CLAUDE_AUTO_BACKGROUND_TASKS` | `RYUZI_AUTO_BACKGROUND_TASKS` |
| `CLAUDE_CODE_BG_TASKS_REPORT_RUNNING` | `RYUZI_BG_TASKS_REPORT_RUNNING` |
| `CLAUDE_CODE_DISABLE_QUIET_BACKGROUND_WAIT` | `RYUZI_DISABLE_QUIET_BACKGROUND_WAIT` |

## Interfaces

Consumes (exists at this ticket's base):
- Background commands, their output files, notifications and the notification Turns of print mode (existing, R27).
- The PostToolUse hook for a completed Bash call (existing, F10's).
Produces (exact, because later tickets and the ledger build on it):
- `The boolean switch RYUZI_AUTO_BACKGROUND_TASKS, read by print mode from the environment`
- `ledger rows R28, R33, R34 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given the recorded case `bs-read-ended` (a background Bash call `echo OUT_1; echo OUT_2`, a PostToolUse hook for Bash, and a PreToolUse hook for Read that sets `file_path` to the output file), when Ryuzi replays it, then the PostToolUse hook runs once after the background start with `tool_name` `Bash` and a `tool_response` whose keys are `stdout`, `stderr`, `interrupted`, `isImage`, `noOutputExpected`, `backgroundTaskId` and `backgroundOutputPath`; the Read result is `1\tOUT_1\n2\tOUT_2\n3\t\n4\t[exited with code 0]\n5\t`; and the run makes 3 Provider requests with the recorded stdout record sequence. Verify: `background_task_read_print` in `apps/cli/tests/tool_loop.rs` replays the second case of `tests/fixtures/background/background-task-read-print.json`.
- [ ] AC2 Given `RYUZI_PRINT_BG_WAIT_CEILING_MS` unset, set to `abc`, or set to `-1`, then the ceiling is 600000 ms; given `0`, there is no ceiling; given `3000`, it is 3000 ms. Verify: a unit test of the function that reads the value (source: `chunk-2ehfnc4p.js` `wuo=600000`, and `chunk-reem340j.js`, `Number.isFinite(ct)&&ct>=0?ct:wuo`).
- [ ] AC3 Given a ceiling of 3000 ms and a background command that is still running after the last Turn, when the ceiling has passed, then print mode stops the command, writes the stderr line `Background tasks still running <time> after the last turn (<tasks>); stopping them. Set RYUZI_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely.` once, and ends. `<time>` and `<tasks>` follow the new recording. Verify: an AS3 test with the mock Provider against a new recording tests/fixtures/background/bg-wait-ceiling-print.json, recorded with `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=3000` (source: `chunk-jweyq8hm.js`). The recording also fixes the exit status, the task records of the stop and the output file's last line.
- [ ] AC4 Given `RYUZI_DISABLE_BACKGROUND_TASKS=1` and a Model reply that calls Bash with `run_in_background` true, then the offered Bash input keys, the call's result and the stream records are those of a new recording tests/fixtures/background/bg-switch-disable-print.json, recorded with `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`. Verify: an AS3 test with the mock Provider.
- [ ] AC5 Given `RYUZI_AUTO_BACKGROUND_TASKS=1`, print mode, and a foreground Bash command that runs longer than 120000 ms, then the command moves to the background at 120000 ms and the call's result and the stream records are those of a new recording tests/fixtures/background/bg-switch-auto-print.json, recorded with `CLAUDE_AUTO_BACKGROUND_TASKS=1` and a case timeout above 130 seconds (source: `chunk-jxetey4p.js`, `autoBackgroundMs:...120000`). Verify: an AS3 test with the mock Provider and a controllable clock.
- [ ] AC6 Given `RYUZI_BG_TASKS_REPORT_RUNNING` unset, set to `1` and set to `0`, then the requests that follow a background start carry what the three runs of a new recording tests/fixtures/background/bg-switch-report-running-print.json show (the reference reads the variable as unset, true and false: `chunk-f1eyh2mj.js`, `Mvn` and `e2i`). Verify: an AS3 test with the mock Provider.
- [ ] AC7 Given `RYUZI_DISABLE_QUIET_BACKGROUND_WAIT=1` and a run that waits for a background command after its last Turn, then the requests, the notification Turns and the stream records are those of a new recording tests/fixtures/background/bg-switch-quiet-wait-print.json (source: `chunk-jweyq8hm.js`). Verify: an AS3 test with the mock Provider.
- [ ] AC8 The ledger rows of R28 and R33 name their new proof and are `delivered`. The row of R34 names the new proof and is `partial`, with a gap that names `RYUZI_DISABLE_BG_SHELL_PRESSURE_REAP` and `RYUZI_DISABLE_BG_EXIT_HANDOFF`. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records. By ADR 0025, the tool names, the input keys with their types and the short functional result texts are compared verbatim. Tool descriptions, system-prompt text and longer guidance paragraphs in results are Ryuzi's own wording and are compared by the facts they carry. The stderr line of AC3 is user-facing, not Provider-bound, and is compared verbatim after the identity substitution.

Guards, true today and kept: print mode waits for a running background command and runs a notification Turn for each end (R27's tests), and a call to Bash without `run_in_background` is not moved to the background.

## Edge cases to pin

- Two background commands, one ended and one running when the ceiling passes: only the running one is stopped.
- The ceiling counts from the end of the last Turn, not from the start of the run.

## Scope

Owns: background-switches, and the state and proof of the ledger rows of R28, R33 and R34.
Touches shared: the PostToolUse hook call for a background start (one call site; the hook itself is F10's).
Out of scope: `RYUZI_DISABLE_BG_SHELL_PRESSURE_REAP` (the harness cannot make memory pressure) and `RYUZI_DISABLE_BG_EXIT_HANDOFF` (it acts inside a background Session, which 16 builds). Both wait for the owner's answer reported with this review.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/background-task-read-print.json`. The others are new.
- Recording uses the harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`: print mode, loopback, `env` in the case, `timeout` in the case.
- The test of AC1 lives in `apps/cli/tests/tool_loop.rs`, and its comment explains why `bs-read-ended` was left out.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
