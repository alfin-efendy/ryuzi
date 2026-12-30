---
id: f10-extensions-and-hooks/16
type: story
title: "The interactive shell runs hooks and disableAllHooks stops them"
status: ready-for-agent
blocked_by: []
covers: [R26, R27, R28, R75]
areas: [hooks/shell]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The interactive shell runs hooks and disableAllHooks stops them

## Outcome

The interactive shell runs the hooks of the trusted sources and shows their blocks, errors and context in the transcript, `disableAllHooks` stops them, and `/hooks` matches its fixtures. `--bare` skips the hooks of settings files and installed plugins. Demo path: open the shell with a PreToolUse hook that refuses a call and read the transcript.

## Why

The shell runs the PreToolUse, PostToolUse, PostToolUseFailure, SessionStart, UserPromptSubmit and Stop hooks and no other event, and no passing test compares the transcripts of the three fixtures of R26. The ignored pseudo-console test is not a proof. No shell test holds PreToolUse, PostToolUse and PostToolUseFailure to `disableAllHooks`, two panel fixtures are named by no passing test, and `--bare` is accepted and does nothing. Spec: f10-extensions-and-hooks R26, R27, R28, R75.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The shell's hook runner for the six events above, and `/hooks` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the fixtures `tests/fixtures/extensions/user-and-flag-hooks-untrusted-120x40-and-print.json`, `tests/fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json` and `tests/fixtures/extensions/plugin-dir-120x40.json`, when the shell replays them, then the transcript rows that show a hook's block, error or context equal the recordings. Verify: tests that run in the default `cargo test` and drive the shell with keys, as those of `apps/cli/src/adapters/input/tui/tests/shell_hooks.rs` do, compare the rows of each fixture. The ignored pseudo-console test of `apps/cli/tests/terminal_hooks.rs` does not count.
- [ ] AC2 Given `disableAllHooks` true, when the shell runs a turn with a Bash call, then no PreToolUse, PostToolUse or PostToolUseFailure hook of a settings file or of a plugin runs, and the plugin's skills and commands stay loaded. Verify: a test at AS2 (the SessionStart, UserPromptSubmit and Stop hooks already have one).
- [ ] AC3 Given `tests/fixtures/extensions/hooks-panel-empty-120x40.json` and the panel steps of `tests/fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json`, then `/hooks` equals them. Verify: tests under `apps/cli/src/adapters/input/tui/tests/hooks.rs` name and compare both.
- [ ] AC4 The ledger row of R26 loses from its gap the three fixtures and the ignored test, and names no event that tickets 02 to 15 have delivered; when all of them are done it has the state `delivered` and no gap. The row of R28 has the state `delivered` and no gap. The row of R27 names the new tests as proof and has the state `delivered` once `f02-terminal-interaction/30` has built the status line command (see Scope), and until then keeps `partial` with a gap that says so. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 R75: Given `--bare` or `RYUZI_SIMPLE=1` (the comparator's `CLAUDE_CODE_SIMPLE`; Ryuzi never reads the `CLAUDE_` name, ADR 0004), then the hooks of the settings files and of an installed plugin do not run, features built into Ryuzi keep working, a skill still resolves by `/skill-name`, and `--bare` sets `RYUZI_SIMPLE` to 1, as a new recording of the reference shows. Verify: a test at AS1 compares that recording. The ledger row of R75 names that test as its proof, and its gap names each part of the reference's help for `--bare` that this ticket does not build (LSP, plugin sync, attribution, background prefetches, keychain reads, the hooks of an organization's managed plugins) and says which parts another family owns: auto memory and instruction file discovery are `f07-context-and-memory` R6 and R42.

## Test seam

AS2 on conhost, as the root spec defines it, for AC1 to AC3. AS1 for AC5, with a hook in the user's settings file and a fresh profile.

## Scope

Owns: hooks/shell, and the effect of `--bare` on hooks.
Touches shared: the parsing of `--bare` (accepted today, shown in help only). `f07-context-and-memory/30` also wires `--bare`, to auto memory; whichever ticket lands second reuses the parse of the first.
Out of scope: The hook events themselves (02 to 15) and the trust gate for a workspace's hooks (`f09/R38`). The status line command, which `f02-terminal-interaction/30` builds: Ryuzi runs none at this ticket's base, so the half of R27 about it has no counterpart to test until that ticket is done, and the test that `disableAllHooks` stops it is added with or after that ticket.

## Hints (may be stale)

The reference's help text for `--bare` is in `tests/fixtures/cli/root-help.json`; Ryuzi's own help names `RYUZI_SIMPLE=1` (`apps/cli/src/adapters/input/cli/help.rs`). The harness rules for the new recording of AC5 are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`; a hook command starts a shell, so that case runs outside the command sandbox.

## Open questions

None.
