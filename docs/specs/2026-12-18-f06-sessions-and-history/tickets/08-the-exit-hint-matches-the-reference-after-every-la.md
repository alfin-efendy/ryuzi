---
id: f06-sessions-and-history/08
type: story
title: "The exit hint matches the reference after every launch"
status: ready-for-agent
blocked_by: [03, 09]
covers: [R15]
areas: [sessions/exit-hint]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The exit hint matches the reference after every launch

## Outcome

The resume hint on exit equals the recordings, including its dim cells and the two variables that change it. Demo path: exit after each launch kind and compare with the fixtures.

## Why

The hint after command-only launches, its dim cells, the options it keeps after a reopen and the two hint variables are compared by no test, and the two variables are recorded by no fixture. Spec: f06-sessions-and-history R15.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/command-only-exits-120x40.json`, `tests/fixtures/sessions/hint-cell-attributes-120x40.json`, `tests/fixtures/sessions/resume-hint-options-120x40.json` and `tests/fixtures/sessions/resume-hint-reopen-120x40.json`, recorded on the reference build 2.1.337 (existing).
- The tests `the_exit_hint_repeats_the_launch_options_that_need_no_quoting`, `resume_hint_options` and `resume_hint_reopen` (existing).
- `ryuzi --model <model> --continue --effort <level>` in the shell opens the newest Session of the working directory on that Model and effort (from 03).
- `ryuzi --name <name>` in the shell names the new Session, and `--name` also names the fork of `--resume <id> --fork-session` (from 09).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's exit hint with `CLAUDE_CODE_RESUME_HINT_COMMAND` set and with `CLAUDE_CODE_RELAUNCH_RESUME_HINT_FLAGS` set is recorded as tests/fixtures/sessions/resume-hint-variables-120x40.json, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Each variable is set to a value that shows its effect (a launcher program for the first, the flags that the hint may repeat for the second) and once to an empty value. Verify: manual: the fixture exists and names the reference build, and the pull request names the recording steps.
- [ ] AC2 Given each launch of the four existing recordings (the command-only launches `/login`, `/model` and `/tui`, the eight option variants of `resume-hint-options-120x40.json` including `rho-model-eq`, `rho-effort` and `rho-model-effort`, and `--continue`, `--resume` and `--resume --fork-session --name` after a reopen), when the shell exits, then the hint text, its two dim rows (`[1, 0, 25, "dim"]` and `[2, 0, 52, "dim"]` in the recording) and the repeated options equal the recording, with the product name and its command name in place of the reference's (ADR 0003). Verify: a test at the shell seam compares the four fixtures.
- [ ] AC3 Given `RYUZI_RESUME_HINT_COMMAND` set, and given `RYUZI_RELAUNCH_RESUME_HINT_FLAGS` set (ADR 0004 names the reference's `CLAUDE_CODE_` variables so, and Ryuzi never reads the `CLAUDE_CODE_` names), when the shell exits, then the hint follows the recording of AC1, and a test with the reference's names set leaves the hint as if neither were set. Verify: a test at the shell seam compares tests/fixtures/sessions/resume-hint-variables-120x40.json, setting each Ryuzi name where the recording sets the reference's.
- [ ] AC4 The ledger row of R15 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Edge cases to pin

- A hint that repeats an option value with spaces is not recorded (`resume-hint-options-120x40.json`: those three variants were left out). No test compares it.
- `/tui classic` and `/tui fullscreen` leave no transcript and no hint (`command-only-exits-120x40.json`), and `/login` and `/model` leave one transcript, one history entry and a hint that agree on the Session ID.

## Scope

Owns: sessions/exit-hint.
Touches shared: the launch parser (03's `--continue` options and 09's `--name`).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
