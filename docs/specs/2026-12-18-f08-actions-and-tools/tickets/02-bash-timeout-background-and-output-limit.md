---
id: f08-actions-and-tools/02
type: story
title: "Bash timeouts, background moves and the output limit follow the reference"
status: ready-for-agent
blocked_by: []
covers: [R2, R3, R4]
areas: [bash/process-control]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Bash timeouts, background moves and the output limit follow the reference

## Outcome

A Bash command that reaches its timeout is ended or moved to the background where the reference moves it, output over the limit is saved and previewed with the limit the reference reads, and a command moved to the background gets the background timeout. Demo path: run a slow command, a command with long output and a backgrounded command in a print run and compare each with its recording.

## Why

The moment of the move to the background, the inline output limit and the background timeout are neither read nor measured. Spec: f08-actions-and-tools R2, R3, R4.

The recordings so far run `sleep 8` (`tests/fixtures/authorization/bash-failures-print.json`, `tests/fixtures/authorization/bash-process-control-print.json`). By default the comparator's source never moves a command whose first word is `sleep` (the list `W9i` in `chunk-apeq4vjx.js`), which is why those recordings show exit code 143 and no move. No recording shows a move.

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): `BASH_DEFAULT_TIMEOUT_MS`, `BASH_MAX_TIMEOUT_MS`, `BASH_MAX_OUTPUT_LENGTH` and `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` carry no `CLAUDE_` prefix, so they keep their names. `crates/ryuzi-engine/src/application/tools/bash.rs` already reads the first two so. `CLAUDE_CODE_AUTO_BACKGROUND_TIMEOUT_MS` becomes `RYUZI_AUTO_BACKGROUND_TIMEOUT_MS`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name. `bashOutputMaxChars` is a settings key and keeps its name.

Words, by [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) and [ADR 0079](../../../adr/0079-word-the-prose-sent-to-the-provider-for-each-provider.md): a result text with a long guidance part is compared by its functional part verbatim and by the facts the rest carries, not by its words. For the move to the background, the functional part is the opening sentence `Command did not complete within its <n>s timeout and was moved to the background (ID: <id>). Output is being written to: <path>.`, where `<n>` is the timeout in milliseconds divided by 1000, rounded, and at least 1. The guidance after it is Ryuzi's own wording. Its facts, as the recording shows them, are that the command runs now, that a second copy must not be started, how to stop it (the `TaskStop` tool, which `bash.rs` already offers), how the Model is notified and how to read the file. This follows the way `bash.rs` words `started` and `moved`.

## Interfaces

Consumes (exists at this ticket's base):
- `Timeouts::from_env` and the constant `OUTPUT_LIMIT` in `crates/ryuzi-engine/src/application/tools/bash.rs` (existing).
- The `TaskStop` tool and the texts of a background command's start, end and notification in the same file (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in these cases. (a) A command whose first word is not `sleep` and that runs past a `timeout` input, in a print run, and the same with `CLAUDE_CODE_AUTO_BACKGROUND_TIMEOUT_MS` set below that timeout. (b) The same command with the first word `sleep`. (c) A command with output over 30000 characters, with `bashOutputMaxChars` set in the user settings to 5000, to 3000 and to 200000, and with `BASH_MAX_OUTPUT_LENGTH` set alone to 5000. (d) A call with `run_in_background` true. Each fixture states the exit status, the result text, the files the run leaves and the processes still running. A Bash command cannot run inside the harness sandbox (`TASK-HEADER.md`, the section on cases in which the comparator starts a shell), so the pull request names the run made outside it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a command whose first word is not `sleep` and that reaches its timeout, when the print run decides it, then the result opens with the functional sentence above, carries the facts of the guidance, and the command's process is left running as recorded. Given the same command with the first word `sleep`, then the result is `Exit code 143` with `Command timed out after <n>s`, as `tests/fixtures/authorization/bash-failures-print.json` records. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given `RYUZI_AUTO_BACKGROUND_TIMEOUT_MS` below a call's timeout and a command whose first word is not `sleep`, then the call is moved to the background at the smaller of its timeout and the larger of that value and 2000 ms, as recorded. Given the variable unset, then the call is moved at its own timeout. Given `CLAUDE_CODE_AUTO_BACKGROUND_TIMEOUT_MS` set and `RYUZI_AUTO_BACKGROUND_TIMEOUT_MS` unset, then the timeout is unchanged. Verify: a test at the print seam compares the fixtures, and a unit test of the timeout rule covers the `CLAUDE_` name.
- [ ] AC4 Given `bashOutputMaxChars` and a successful command whose output is over the limit, then the limit is the setting clamped to 4000 to 128000, and the preview and the saved file equal the recording. Given `BASH_MAX_OUTPUT_LENGTH` alone, then the result equals the recording. By the comparator's source the variable does not move the inline limit, which stays 30000, and only sizes the window for reading the saved output back (`chunk-w5hzhzjk.js`, the description of `bashOutputMaxChars`: "When set, this also replaces BASH_MAX_OUTPUT_LENGTH, which on its own only sizes the read-back window"). Verify: a test at the print seam compares the fixtures.
- [ ] AC5 Given `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` and a command in the background in a print run, then the time limit Ryuzi sets is the one the comparator's source computes on Windows: the larger of 1800000 ms and the variable's value, then at least `BASH_DEFAULT_TIMEOUT_MS`, then at most the background maximum (`hGt` in `chunk-2zd4kac9.js`, without the vendor's experiment overrides, which Ryuzi has none of). A measurement would need a run of over 30 minutes, so this is pinned from the source and not from a recording. Verify: a unit test of the limit with the variable unset, at 1000000, at 1900000 and above the maximum.
- [ ] AC6 The ledger row of R2 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R3 has the state `partial`, with the new tests as proof and the gap that the Bash output audience note (`CLAUDE_CODE_BASH_OUTPUT_AUDIENCE_NOTE`, a note that the comparator adds in the shell for long output) is not built. The row of R4 has the state `partial`, with the new tests as proof and the gap that the effect of `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` is read from the source and not measured. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk. AC5 is a unit test.

## Scope

Owns: bash/process-control.
Touches shared: none.
Out of scope: the shell variables (03), the diff of a command's files (04), sandboxing (19), the Bash output audience note, the switches that turn background tasks off (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`, f12/R34) and the cap on a sub-agent's foreground command (f12).

## Hints (may be stale)

- The move and its conditions: `n8i` (the value `Ws`) in `chunk-apeq4vjx.js`, and `Pmo` in `chunk-gesrh5jd.js`. The result text: `Doi` in `chunk-apeq4vjx.js`.
- The inline limit: `utt` in `chunk-jwqx1m71.js`.

## Open questions

None.
