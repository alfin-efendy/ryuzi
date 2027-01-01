---
id: f08-actions-and-tools/02
type: story
title: "Bash timeouts and background moves follow the reference"
status: ready-for-agent
blocked_by: []
covers: [R2, R4]
areas: [bash/process-control]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Bash timeouts and background moves follow the reference

## Outcome

A Bash command that reaches its timeout is ended or moved to the background where the reference moves it, in print mode, in the shell and in a sub-agent. A command that begins with a long `sleep` runs. Demo path: run `sleep 40; echo done` with a `timeout` of 2000 in a print run and compare the result with its recording.

## Why

The main conversation's move in print mode is built and recorded (f12-background-and-delegated-work/13, `tests/fixtures/background/bg-switch-auto-print.json`, `tests/fixtures/authorization/bash-timeout-units-print.json`, `tests/fixtures/authorization/bash-timeout-after-output-120x40.json`). What is left is the shell, Ctrl+B, a sub-agent's command, the variable for the move and the background timeout. Spec: f08-actions-and-tools R2, R4.

2.1.349 changed a command with a long `sleep`: it runs in place of being blocked, and it moves to the background at its timeout, or when the user sends a message. Ryuzi refuses it (`blocked` in `crates/ryuzi-engine/src/application/tools/bash.rs`), and never moves a command whose first word is `sleep`, as 2.1.337 did (`W9i` in `chunk-apeq4vjx.js`). The strings of 2.1.358 still hold a text that begins "Foreground `sleep` is blocked", so the recording shows when that text applies.

2.1.340 mended commands on Windows that keep running after the user stops them, on an unreachable network drive or over SSH. Ryuzi ends the job of the command and then waits for the shell without a limit (`child.wait()` in `crates/ryuzi-engine/src/adapters/output/tools.rs`).

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): `BASH_DEFAULT_TIMEOUT_MS`, `BASH_MAX_TIMEOUT_MS` and `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` carry no `CLAUDE_` prefix, so they keep their names. `crates/ryuzi-engine/src/application/tools/bash.rs` already reads the first two so. `CLAUDE_CODE_AUTO_BACKGROUND_TIMEOUT_MS` becomes `RYUZI_AUTO_BACKGROUND_TIMEOUT_MS`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name.

Words, by [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) and [ADR 0079](../../../adr/0079-word-the-prose-sent-to-the-provider-for-each-provider.md): a result text with a long guidance part is compared by its functional part verbatim and by the facts the rest carries, not by its words. For the move to the background, the functional part is the opening sentence `Command did not complete within its <n>s timeout and was moved to the background (ID: <id>). Output is being written to: <path>.`, where `<n>` is the timeout in milliseconds divided by 1000, rounded, and at least 1. The guidance after it is Ryuzi's own wording. Its facts, as the recording shows them, are that the command runs now, that a second copy must not be started, how to stop it (the `TaskStop` tool, which `bash.rs` already offers), how the Model is notified and how to read the file. This follows the way `bash.rs` words `started` and `moved`.

## Interfaces

Consumes (exists at this ticket's base):
- `Timeouts::from_env` in `crates/ryuzi-engine/src/application/tools/bash.rs`, and the move of a print run's command at its timeout (existing).
- The `TaskStop` tool and the texts of a background command's start, end and notification in the same file (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in these cases. (a) A command whose first word is not `sleep` and that runs past a `timeout` input, in a print run, and the same with `CLAUDE_CODE_AUTO_BACKGROUND_TIMEOUT_MS` set below that timeout. (b) `sleep 40`, `sleep 40; echo done` and `sleep 5; echo done`, each with a `timeout` of 2000 and with none, in a print run and in the shell, and in the shell with a message sent while the command sleeps. (c) A command in the shell that reaches its timeout, one that Ctrl+B moves, and one of a sub-agent that reaches its timeout. (d) A call with `run_in_background` true. Each fixture states the exit status, the result text, the files the run leaves and the processes still running. A Bash command cannot run inside the harness sandbox (`TASK-HEADER.md`, the section on cases in which the comparator starts a shell), so the pull request names the run made outside it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a command that begins with `sleep`, of any length, then it is run, moved, ended or refused as the recording of case (b) shows, also when the user sends a message. The cases of `tests/fixtures/authorization/bash-failures-print.json` and `tests/fixtures/authorization/bash-process-control-print.json` that 2.1.358 answers otherwise are named in the new fixture, and their tests follow it. Verify: a test at each seam compares the fixtures.
- [ ] AC3 Given a command in the shell, one that Ctrl+B moves and one of a sub-agent, when each reaches its timeout, then it is moved or ended as the recording of case (c) shows, with the functional sentence above where it moves. The move in print mode stays as today. Verify: a test at the shell seam compares the fixtures, and the tests of `apps/cli/tests/print/switches.rs` stay green.
- [ ] AC4 Given `RYUZI_AUTO_BACKGROUND_TIMEOUT_MS` below a call's timeout, then the call is moved to the background at the smaller of its timeout and the larger of that value and 2000 ms, as recorded. Given the variable unset, then the call is moved at its own timeout. Given `CLAUDE_CODE_AUTO_BACKGROUND_TIMEOUT_MS` set and `RYUZI_AUTO_BACKGROUND_TIMEOUT_MS` unset, then the timeout is unchanged. Verify: a test at the print seam compares the fixtures, and a unit test of the timeout rule covers the `CLAUDE_` name.
- [ ] AC5 Given `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` and a command in the background in a print run, then the time limit Ryuzi sets is the one the comparator's source computes on Windows: the larger of 1800000 ms and the variable's value, then at least `BASH_DEFAULT_TIMEOUT_MS`, then at most the background maximum (`hGt` in `chunk-2zd4kac9.js`, without the vendor's experiment overrides, which Ryuzi has none of). A measurement would need a run of over 30 minutes, so this is pinned from the source and not from a recording. Verify: a unit test of the limit with the variable unset, at 1000000, at 1900000 and above the maximum.
- [ ] AC6 Given a command that does not end at once when it is stopped, because the system holds its shell, then the Turn ends within 5 seconds all the same, and the command is ended as soon as the system lets go of it. Verify: a test of the process adapter with a child that is held.
- [ ] AC7 The ledger row of R2 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R4 has the state `partial`, with the new tests as proof and the gap that the effect of `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` is read from the source and not measured. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell at AS2 for the cases of (b) and (c). AC5 is a unit test, and AC6 a test of the process adapter.

## Scope

Owns: bash/process-control.
Touches shared: none.
Out of scope: the output limit (31), the shell variables (03), the diff of a command's files (04), sandboxing (19), the switches that turn background tasks off (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`, f12/R34) and the cap on a sub-agent's foreground command (f12). A `timeout` over 10 minutes, which 2.1.346 mended in print mode, needs nothing here: `Timeouts::of` cuts a timeout at the maximum only.

## Hints (may be stale)

- The move and its conditions: `n8i` (the value `Ws`) in `chunk-apeq4vjx.js`, and `Pmo` in `chunk-gesrh5jd.js`. The result text: `Doi` in `chunk-apeq4vjx.js`.

## Open questions

None.
