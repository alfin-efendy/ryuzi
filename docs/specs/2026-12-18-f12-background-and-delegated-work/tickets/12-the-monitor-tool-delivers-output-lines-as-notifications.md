---
id: f12-background-and-delegated-work/12
type: story
title: "The Monitor tool delivers output lines as notifications"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [background-monitor]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: The Monitor tool delivers output lines as notifications

## Outcome

Print mode's main conversation already runs Monitor (ADR 0070). What is left is the part ADR 0070 leaves out: Monitor in the interactive shell, and the `persistent` input. Demo path: in the interactive shell, ask the Model to watch a three-second command with Monitor, and read the call row, one event row per output line and the stream-ended row.

## Why

The open work of R30. Spec: f12-background-and-delegated-work R30, whose row reads `in; Deviates: ADR 0070`.

## Interfaces

Consumes (exists at this ticket's base):
- Print mode's Monitor tool, its notifications, its timeout and its stop by TaskStop (existing, ADR 0070).
- The interactive shell's background task list and its notification rows (existing, R31).
Produces (exact, because later tickets and the ledger build on it):
- `the shell offers command Monitor with persistent watches`

## Acceptance criteria

- [ ] AC1 Given the interactive shell, `--permission-mode default`, a rule that allows `Monitor`, and a Model reply that calls Monitor with `command` `for i in 1 2 3; do echo MON_$i; sleep 1; done`, `description` `m` and `timeout_ms` `10000`, when the run finishes, then the screen shows the rows `Monitor(m)`, `Monitor started · task <id> · timeout 10s`, `Monitor event: MON_1 · m`, `Monitor event: MON_2 · m`, `Monitor event: MON_3 · m` and `Monitor "m" stream ended`, in that order, with the identity substitution of ADR 0003. Verify: an AS2 test on conhost (ADR 0001) against `tests/fixtures/background/bg-monitor-tty-120x40.json` (the `MON_T1` through `MON_END` steps in `launches[0]`).
- [ ] AC2 Given a Monitor call with `persistent` true and `timeout_ms` 1000, when 3 seconds have passed, then the monitor still runs, its start result reports `timeoutMs` 0 and `persistent` true, and `TaskStop` with its `task_id` ends it. Verify: an AS3 test with the mock Provider, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds (source: `chunk-pttehbb1.js`, command result `timeoutMs:A?0:S,persistent:A`).
- [ ] AC3 Keep the `ws` refusal. R30 remains `partial` with 12 as ticket, both tests and a gap naming `ws`. Verify: test refusal without a connection, regenerate and commit the index, then run `make docs-check`.
- [ ] AC4 Amend ADR 0070 through an Amended by link and a dated record in the existing form. State the interactive offer, persistent command lifetime, unchanged print schema, permission checks and remaining WebSocket refusal. Preserve the original decision. Verify: inspect the linked decisions and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). AC2 uses a terminal launch with an allow rule in `local_settings` and a command emitting a marker after three seconds. Mark it for the outside-sandbox harness run. Capture the journal start result and late event. Compare `expected.journal.toolUseResults[1].value.persistent` of AC1 as the false control. The queue cannot insert the generated id into TaskStop. Test the stop separately on Ryuzi with that id using ADR 0070 and mark it source-based and unmeasured in the gap.

AC1: the interactive screen on conhost (AS2). AC2: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records. By ADR 0025, the tool name, the input keys with their types and the short functional result texts are compared verbatim. Compare the descriptions for command source, event delivery, timeout and how to stop a persistent watch.

Guards, true today and kept: a call with `ws` alone is refused in Ryuzi's own text (ADR 0070), and the recorded print-mode schema carries no `persistent` member (`tests/fixtures/context/bg-select-print.json`, `expected.definitions.Monitor`).

## Scope

Owns: background-monitor, and the state and proof of the ledger row of R30.
Touches shared: shell tool offer and ADR 0070.
Out of scope: WebSocket support and the existing Provider mapping.

## Hints (may be stale)

- Fixtures of this row: `tests/fixtures/background/bg-monitor-print.json`, `tests/fixtures/background/bg-monitor-tty-120x40.json`.
- Print mode's tests: `apps/cli/tests/print/monitor.rs`. The rules of the tool: `crates/ryuzi-engine/src/application/tools/monitor.rs`.
- The reference offers `persistent` only outside print mode. In print mode its schema is the bounded variant without `persistent` (`chunk-pttehbb1.js`).

## Open questions

None.
