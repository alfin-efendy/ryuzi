---
id: f10-extensions-and-hooks/08
type: story
title: "SessionStart sources and SessionEnd run"
status: ready-for-agent
blocked_by: []
covers: [R9, R10]
areas: [hooks/session]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: SessionStart sources and SessionEnd run

## Outcome

SessionStart runs with the sources `resume`, `clear` and `compact`, and SessionEnd runs when a Session ends within `CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS`. Demo path: run `--resume` with a SessionStart hook and read its stdin.

## Why

SessionStart runs with `startup` only, and Ryuzi runs no SessionEnd hook. Spec: f10-extensions-and-hooks R9, R10.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `--resume` or `--continue`, when a print run starts, then SessionStart runs with source `resume` and adds no new hook line, as `tests/fixtures/extensions/session-start-resume-and-continue-print.json` records. Verify: a test at AS1 compares that fixture, and `apps/cli/tests/print/hooks.rs::print_hook_startup_resume_and_continue` is updated.
- [ ] AC2 Given the `clear` and `compact` sources, then SessionStart runs with them in the shell as `tests/fixtures/extensions/session-start-resume-and-clear-120x40.json` records. Verify: a test at AS2 compares that fixture.
- [ ] AC3 Given a SessionEnd hook, when a Session ends, then it runs with the recorded stdin, within the time `CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS` allows. Verify: a test at AS1 compares `tests/fixtures/extensions/session-end-and-notification-print.json`.
- [ ] AC4 The ledger rows of R9, R10 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 for print runs and AS2 on conhost for the shell sources, as the root spec defines them.

## Scope

Owns: hooks/session.
Touches shared: none.
Out of scope: The start of a resumed Session itself (F06).

## Open questions

None.
