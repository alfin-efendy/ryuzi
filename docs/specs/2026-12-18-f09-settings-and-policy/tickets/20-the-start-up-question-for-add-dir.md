---
id: f09-settings-and-policy/20
type: story
title: "The start-up question for --add-dir wraps as recorded"
status: ready-for-agent
blocked_by: []
covers: [R42]
areas: [directories/start-up]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: The start-up question for --add-dir wraps as recorded

## Outcome

After `--add-dir` and the answer `No, start without it` under a 48-character probe root, the notice and the Read prompt that follows show as the recording shows, and the terminal tests can make such a root. Demo path: start the shell with `--add-dir` under a 48-character root, answer No, ask for a read in the added folder, and compare both frames.

## Why

The case `adddir-no-48` of `additional-directories-settings-120x40.json` is skipped by `additional_directories_settings` in `apps/cli/tests/terminal_context.rs`, because the probe's own folder name is too long to leave room for a 48-character root. The start-up question's folder row fits on one row at every length measured. What the root length changes is the notice and the Read prompt: at 48 characters the notice `ℹ Started without --add-dir {home}\extraA · use /add-dir to add a directory` takes 117 columns and stays on one row, and the second choice of the Read prompt takes 105 columns. The cases at 61 and 70 characters are compared already. Spec: f09-settings-and-policy R42.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The terminal test helper `Probe` (`apps/cli/tests/common/shell.rs`, with `dir_of_length`) and the test root (`test_root` in `apps/cli/tests/common/mod.rs`, from `RYUZI_TEST_ROOT`) exist.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a probe whose home folder path is exactly 48 characters, when the shell starts with `--add-dir {home}\extraA`, `No, start without it` is chosen, and `Read the note.` is submitted, then the screens `declinedNoticeAtRoot48` and `declinedReadPromptAtRoot48` of `tests/fixtures/settings/additional-directories-settings-120x40.json` equal Ryuzi's rows: the notice is one row (row 5, no continuation row), and the Read prompt's second choice is one row at 105 columns with the prompt's top row at 27. The settings files are unchanged, the global state file does not name `extraA`, and Esc at the prompt ends the Turn as in the case `adddir-no-61`. Verify: the pseudo-console test (`#[ignore]`, the lane of `additional_directories_settings`) runs the case; the `continue` that skips `adddir-no-48` is gone.
- [ ] AC2 Given a test root of at most 28 characters, when `Probe::new` makes the probe and `Probe::dir_of_length(48)` is called, then the call returns a folder whose path is exactly 48 characters, and the folder name of the probe's own root is at most 16 characters (so that the path of the test root, a backslash, that name and `\w` stay under 48). Given a longer test root, then `dir_of_length` fails with its assertion that names the length, and the test is not skipped. Verify: a unit test of `Probe` in `apps/cli/tests/common/` makes a probe and checks the length of its root folder name; the pull request names the `RYUZI_TEST_ROOT` that the run of AC1 used.
- [ ] AC3 The ledger row of R42 in `ledger.md` reads `delivered`, names the new or changed test in its proof cell, has no gap text and keeps `f09-settings-and-policy/20` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out. The profile and settings files are read after the run (AS4).

## Edge cases to pin

- The banner rows 1 to 3 name the product and its Model, so the test compares them against Ryuzi's own banner, as it does for the other cases.

## Scope

Owns: directories/start-up.
Touches shared: `Probe::new` in `apps/cli/tests/common/shell.rs`, which every terminal test uses. Only the name of the probe's root folder changes (a shorter name made of the process id, the counter and a short nonce); nothing that a test reads from it changes.
Out of scope: `/add-dir` (21) and the notice's own wording, which is compared already at 61 and 70 characters.

## Hints (may be stale)

The comparison code of `additional_directories_settings` already maps `declinedNoticeAtRoot48` and `declinedReadPromptAtRoot48` to the right steps, so it needs only the removed `continue` and a probe that can make the root.

## Open questions

None.
