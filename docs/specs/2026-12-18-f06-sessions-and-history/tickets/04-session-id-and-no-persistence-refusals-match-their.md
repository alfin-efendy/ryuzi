---
id: f06-sessions-and-history/04
type: story
title: "Session ID and no-persistence refusals match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R6, R7]
areas: [sessions/refusals]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Session ID and no-persistence refusals match their fixtures

## Outcome

Every refusal of `--session-id` and `--no-session-persistence` in the shell equals its recording, in a trusted Workspace and before the trust dialog. Demo path: launch each refused combination in a pseudo-console and compare with `tests/fixtures/sessions/trusted-refusals-120x40.json`, `tests/fixtures/sessions/refusals-before-trust-120x40.json` and the new recording of AC1.

## Why

The refusals of `--session-id` in a trusted shell and before the trust dialog, and of `--no-session-persistence` outside print mode, are compared by no test. The shell's refusal of `--session-id` with `--continue` or `--resume` is recorded by no fixture. Spec: f06-sessions-and-history R6, R7.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/trusted-refusals-120x40.json` (an ID in use, `--no-session-persistence`, an invalid ID, in a trusted Workspace) and `tests/fixtures/sessions/refusals-before-trust-120x40.json` (the same three before the trust dialog), recorded on the reference build 2.1.337 (existing).
- The test `session_id_names_a_new_shell_session_and_its_refusals_leave_the_console_named` and `assert_refused_before_the_shell` in `apps/cli/tests/terminal_sessions.rs` (existing).
- The print recording `tests/fixtures/sessions/print-session-id.json`, which holds the message `Error: --session-id with --continue or --resume also needs --fork-session.` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's shell launches `--session-id <uuid> --continue` and `--session-id <uuid> --resume <id>` (without `--fork-session`) are recorded in a trusted Workspace and before the trust dialog, as tests/fixtures/sessions/session-id-with-reopen-refusals-120x40.json, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The recording says whether the refusal comes before the dialogs, as the three recorded ones do, and what is on row 0. Verify: manual: the fixture exists and names the reference build, and the pull request names the recording steps.
- [ ] AC2 Given an ID in use or an invalid ID, when the shell launches with `--session-id`, then in a trusted Workspace and before the trust dialog the diagnostic is alone on row 0 of the main screen, the title is the default one, the cursor is visible at row 1 column 0, the exit status is 1, no request is sent, and `.claude.json` and the seeded journal are unchanged byte for byte. Verify: a test at the shell seam compares `tests/fixtures/sessions/trusted-refusals-120x40.json` and `tests/fixtures/sessions/refusals-before-trust-120x40.json`.
- [ ] AC3 Given `--session-id` with `--continue` or with `--resume <id>` and no `--fork-session`, when the shell launches, then the grid, the title, the exit status and the unchanged files equal tests/fixtures/sessions/session-id-with-reopen-refusals-120x40.json. Verify: a test at the shell seam compares that fixture.
- [ ] AC4 Given `--no-session-persistence` in the shell, when it launches, then the refusal `Error: --no-session-persistence only works with --print.` equals the recordings, trusted and before the trust dialog. Verify: a test at the shell seam compares `tests/fixtures/sessions/trusted-refusals-120x40.json` and `tests/fixtures/sessions/refusals-before-trust-120x40.json`.
- [ ] AC5 The ledger rows of R6, R7 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The tests are in the pseudo-console lane of `apps/cli/tests/terminal_sessions.rs`.

## Edge cases to pin

- A repeat of a refused launch gives the same row, title, cursor and outcome (`trusted-refusals-120x40.json`, after-refusal repeats).
- In the fresh profile no key is needed to see the diagnostic; in the onboarding profile Enter still shows it (`refusals-before-trust-120x40.json`).

## Scope

Owns: sessions/refusals.
Touches shared: none.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
