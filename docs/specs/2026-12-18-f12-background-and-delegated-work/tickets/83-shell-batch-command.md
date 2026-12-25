---
id: f12-background-and-delegated-work/83
type: story
title: "Run /batch from the shell"
status: ready-for-agent
blocked_by: [26]
covers: [R78]
areas: [batch-command-shell]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 83: Run /batch from the shell

## Outcome

`/batch <instruction>` works in the interactive shell as it does in print mode. Demo path: in a git repository type `/batch rename the config module`, and see the plan prompt sent as a Turn.

## Why

Only print mode knows `/batch`. The shell treats it as an unknown command. Spec: f12-background-and-delegated-work R78.

## Interfaces

Consumes (exists at this ticket's base):
- The batch command of print mode, with its expansion and refusals (from 26).
Produces (exact, because later tickets and the ledger build on it):
- `the shell runs /batch with the expansion of print mode`

## Acceptance criteria

- [ ] AC1 The interactive reference is recorded: the menu row of `/batch`, a submission with an instruction, one without, and one outside a repository. Verify: a new recording `batch-command-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 A submission in a repository sends the same expansion as print mode and draws the row AC1 recorded. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/slash_recordings.rs`.
- [ ] AC3 Without an instruction and outside a repository the shell sends no request and shows what AC1 recorded. Verify: a unit test for each case.
- [ ] AC4 The command is in the menu and in `/help` where the recording has it. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/menu_recordings.rs`.
- [ ] AC5 The ledger row of R78 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam against the offline Provider.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: batch-command-shell.
Touches shared: the shell's command table.
Out of scope: the plan and the agents' pull requests, which need a remote; the expansion outside git through a WorktreeCreate hook (F10).

## Hints (may be stale)

- The function to change most is the shell's command dispatch in `conversation/submit.rs`. The expansion is `crates/ryuzi-engine/src/domain/batch.rs`, called in print mode from `print.rs`.

## Open questions

None.
