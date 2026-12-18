---
id: f12-background-and-delegated-work/12
type: story
title: "The Monitor tool delivers output lines as notifications"
status: draft
blocked_by: []
covers: [R30]
areas: [background-monitor]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: The Monitor tool delivers output lines as notifications

## Outcome

R30 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Print mode's main conversation already runs Monitor (ADR 0070). What is left is the part ADR 0070 leaves out: Monitor in the interactive shell, and the `persistent` input. Demo path: in the interactive shell, ask the Model to watch a three-second command with Monitor, and read the call row, one event row per output line and the stream-ended row.

## Why

The open work of R30. Spec: f12-background-and-delegated-work R30, whose row reads `in; Deviates: ADR 0070`.

## Interfaces

Consumes (exists at this ticket's base):
- Print mode's Monitor tool, its notifications, its timeout and its stop by TaskStop (existing, ADR 0070).
- The interactive shell's background task list and its notification rows (existing, R31).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R30 of the family are delivered`

## Acceptance criteria

This ticket is held. AC1 and AC2 stand only if the owner answers question 1 below with yes. They are written for the recommended answer.

- [ ] AC1 Given the interactive shell, `--permission-mode default`, a rule that allows `Monitor`, and a Model reply that calls Monitor with `command` `for i in 1 2 3; do echo MON_$i; sleep 1; done`, `description` `m` and `timeout_ms` `10000`, when the run finishes, then the screen shows the rows `Monitor(m)`, `Monitor started · task <id> · timeout 10s`, `Monitor event: MON_1 · m`, `Monitor event: MON_2 · m`, `Monitor event: MON_3 · m` and `Monitor "m" stream ended`, in that order, with the identity substitution of ADR 0003. Verify: an AS2 test on conhost (ADR 0001) against `tests/fixtures/background/bg-monitor-tty-120x40.json`.
- [ ] AC2 Given a Monitor call with `persistent` true and `timeout_ms` 1000, when 3 seconds have passed, then the monitor still runs, its start result reports `timeoutMs` 0 and `persistent` true, and `TaskStop` with its `task_id` ends it. Verify: an AS3 test with the mock Provider, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds (source: `chunk-pttehbb1.js`, `timeoutMs:h?0:c,persistent:h`).
- [ ] AC3 The ledger row of R30 names the new proof, and its state is `delivered`, as R13's is under its own ADR. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

AC1: the interactive screen on conhost (AS2). AC2: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records. By ADR 0025, the tool name, the input keys with their types and the short functional result texts are compared verbatim. The tool and property descriptions are Ryuzi's own wording and are not compared.

Guards, true today and kept: a call with `ws` alone is refused in Ryuzi's own text (ADR 0070), and the recorded print-mode schema carries no `persistent` member (`tests/fixtures/context/bg-select-print.json`, `expected.definitions.Monitor`).

## Scope

Owns: background-monitor, and the state and proof of the ledger row of R30.
Touches shared: the tool offer of the interactive shell (one entry); ADR 0070, which is amended by the answer to question 1.
Out of scope: the WebSocket source (question 2), the Provider adapter mapping (exists).

## Hints (may be stale)

- Fixtures of this row: `tests/fixtures/background/bg-monitor-print.json`, `tests/fixtures/background/bg-monitor-tty-120x40.json`.
- Print mode's tests: `apps/cli/tests/print/monitor.rs`. The rules of the tool: `crates/ryuzi-engine/src/application/tools/monitor.rs`.
- The reference offers `persistent` only outside print mode. In print mode its schema is the bounded variant without `persistent` (`chunk-pttehbb1.js`).

## Open questions

- Q1 ADR 0070 offers Monitor only to print mode's main conversation and says the interactive shell is offered none. Every remaining gap of R30 lies behind that line, so without an answer no behaviour is left to build here. Does the owner amend ADR 0070 so that the interactive shell offers Monitor (the `command` source and `persistent`)? Recommended: yes, because the owner's ruling of 2026-12-17 keeps the rewrite 1:1, and the comparator offers it there.
- Q2 The WebSocket source (`ws`) is refused in Ryuzi's own text by ADR 0070, and the spec row names it. Is it built, or deferred with a scope change in the spec? Recommended: keep the refusal for now and split `ws` out of R30 as `deferred` in the spec, because it needs a WebSocket client and the domain checks of the reference, and no recording of it exists.
