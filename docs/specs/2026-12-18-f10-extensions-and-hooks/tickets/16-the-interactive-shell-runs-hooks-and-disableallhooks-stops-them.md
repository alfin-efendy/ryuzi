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

The interactive shell runs the hooks of the trusted sources and shows their blocks, errors and context in the transcript, `disableAllHooks` stops them and the status line command, and `/hooks` matches its fixtures. Demo path: open the shell with a PreToolUse hook that refuses a call and read the transcript.

## Why

The shell runs no hook, no test checks that `disableAllHooks` stops the status line command, and two panel fixtures are named by no test. Spec: f10-extensions-and-hooks R26, R27, R28, R75.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the fixtures `tests/fixtures/extensions/user-and-flag-hooks-untrusted-120x40-and-print.json`, `tests/fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json` and `tests/fixtures/extensions/plugin-dir-120x40.json`, when the shell replays them, then the transcript equals the recordings. Verify: tests at AS2 compare the fixtures.
- [ ] AC2 Given `disableAllHooks` true, then no hook and no status line command runs while the plugins stay loaded. Verify: a test at AS2.
- [ ] AC3 Given `tests/fixtures/extensions/hooks-panel-empty-120x40.json` and the panel fixture above, then `/hooks` equals them. Verify: tests under `apps/cli/src/adapters/input/tui/tests/hooks.rs` name and compare both.
- [ ] AC4 The ledger rows of R26, R27, R28 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 R75: `--bare` (and `CLAUDE_CODE_SIMPLE`) starts a minimal mode that skips the hooks of settings and installed plugins, LSP, plugin sync and the other parts its help lists. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R75 names that test as its proof.

## Test seam

AS2 on conhost, as the root spec defines it.

## Scope

Owns: hooks/shell.
Touches shared: none.
Out of scope: The hook events themselves (02 to 15) and the trust gate for a workspace's hooks (`f09/R38`).

## Open questions

None.
