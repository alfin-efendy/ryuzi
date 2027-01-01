---
id: f09-settings-and-policy/18
type: story
title: "Adding and deleting rules in the panel follow the recordings"
status: ready-for-agent
blocked_by: []
covers: [R24, R25]
areas: [permissions/panel-edit]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Adding and deleting rules in the panel follow the recordings

## Outcome

The panel's destination question saves a rule at once on a digit, a save that fails warns as recorded, and a deleted command-line rule no longer allows its command. Demo path: add a rule in each destination by digit and compare each frame and file, lock one settings file and compare the warning, then delete a command-line rule and run the command in the next Turn.

## Why

The digit choices and the failed save are compared by no test. One test is ignored, and its premise is wrong: it deletes the command-line rule `Bash(echo cli-allow)` and expects the next Turn to ask, but the reference runs `echo` without any rule (`fixtures/authorization/bash-process-control-print.json`, and `read_free` in `crates/ryuzi-engine/src/domain/permission.rs` follows it). The test that checks a failed save with `Bash(echo added)` has the same flaw: the command runs without the rule, so it does not show that the rule applies. Spec: f09-settings-and-policy R24, R25.

2.1.348 mended that `/permissions` and `/config` said that a change was made when the settings file could not be written. The recording of 2.1.337 holds that line, `Added allow rule Read(SAVE_MARKER)`, before the warning, so it is recorded again.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The panel, its destination question, the refusing settings port of the test shell (`refusing_shell`) and the Session's rule policy exist.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the three cases of `tests/fixtures/settings/permissions-destination-digits-120x40.json` (digits 1, 2 and 3, on the rule `Bash(echo c09-ask)` added in the Ask tab), when the digit is pressed on the destination question, then:
  - the rule is saved at once to the numbered destination (1 local file, 2 project file, 3 user file) and to that file only;
  - the screen returns to the Ask tab with the frame of `screens.askAfterSave` and the rule listed under `Add a new rule…`;
  - the file holds the recorded bytes, and the user file of digit 3 is rewritten with its keys in the order `disableAutoMode`, `theme`, `permissions`;
  - no request reaches the Provider, and the transcript line after the panel closes is `Added ask rule Bash(echo c09-ask)`.
  Verify: a test at the shell seam presses each digit and compares the frames, the files written and the request count with the fixture, after the settings folder `.claude` becomes `.ryuzi` and `Claude Code` becomes `Ryuzi` (ADR 0003, ADR 0005).
- [ ] AC2 The four cases of `tests/fixtures/settings/permissions-panel-save-failure-120x40.json` are recorded from the reference build 2.1.358 as a new fixture beside it. Given those cases (`save-fail-user`, `save-fail-project`, `save-fail-local` and `save-fail-local-sibling`, each with the target file refused through the test shell's refusing settings port), when `Read(SAVE_MARKER)` is added to the Allow tab, the destination is chosen and the panel is closed with Escape, then:
  - the Allow list shows `Read(SAVE_MARKER)` before the panel closes, and no error shows in the panel;
  - the transcript does not say that the rule was added, unless the new recording does, and holds one warning that reads as recorded. In 2.1.337 it was `⚠ Couldn't save this change to <path>, so it may stop applying when settings change or Ryuzi restarts. Check that the file holds valid JSON and that you can write to it and its folder, then restart Ryuzi and make the change again.`, where `<path>` is `~\profile\settings.json`, `~\ws\.ryuzi\settings.json`, `~\ws\.ryuzi\settings.local.json`, or, when the workspace is outside the home directory, the absolute path of the local file;
  - none of the three files gains the rule.
  Verify: a test at the shell seam compares the joined text of the warning rows (the rows wrap at 120 columns, so the test joins the recorded rows with single spaces and compares the text, not the row breaks), the Allow frame and the files with the new fixture. ADR 0025 does not apply: the warning is short functional text of the interface, so only `Claude Code` becomes `Ryuzi` and `.claude` becomes `.ryuzi`.
- [ ] AC3 Given a command-line allow rule for a command that the read-free rule does not cover (such as `Bash(mkdir cli-allow)`), when the rule is deleted in the panel (`Yes, delete` on the dialog `From CLI argument`) and the next Turn calls that command, then the Session asks and the command does not run. Given the same Turn before the deletion, then the command runs without asking. Verify: the test `a_rule_deleted_in_the_panel_leaves_its_file_and_the_session` in `apps/cli/src/adapters/input/tui/tests/panel.rs` has no `#[ignore]`, its command-line rule and Turn call use the command above in place of `echo cli-allow` (the list rows and the dialog row that name the rule change with it), the rest of its steps are unchanged, and it passes. The comparator does not record a call after a rule is deleted: the expectation follows from the rule being gone.
- [ ] AC4 Given the test `a_change_the_settings_file_refuses_still_applies_and_warns`, then its Turn call and the added rule use a command that the read-free rule does not cover (such as `Bash(mkdir added)`), so that the final assertion shows the rule applying: before the rule was added the same call asks. Verify: the test is changed so, and it passes.
- [ ] AC5 The ledger rows of R24 and R25 in `ledger.md` read `delivered`, name the new tests in their proof cells, have no gap text and keep `f09-settings-and-policy/18` in their ticket cells. Verify: read the rows; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out. The tests of AC1 to AC4 use the shell test harness of `apps/cli/src/adapters/input/tui/tests/panel.rs` (`panel_shell` and `refusing_shell`), which reads the settings files through a log.

## Edge cases to pin

- A digit other than 1, 2 or 3 on the destination question does nothing (the question has three choices).

## Scope

Owns: permissions/panel-edit.
Touches shared: the byte order of the user file written by digit 3, which the settings writer decides (`KEY_ORDER`, `PERMISSION_ORDER` in `crates/ryuzi-engine/src/adapters/output/settings.rs`; 09 owns the order of nested objects).
Out of scope: the panel's navigation (17), the Workspace tab's adds (22), and a lasting choice at a prompt (16).

## Hints (may be stale)

The existing tests are `a_rule_added_in_the_panel_is_saved_where_chosen_and_applies_at_once` and `permissions_panel_session_rule_delete` (`apps/cli/tests/terminal_sessions.rs`). The recording of the failed save holds the target file open for reading only, which Ryuzi's refusing port in the test shell stands in for. The frame rows of the destination question come from `permissions-panel-flows-120x40.json`, `screens.askDestination.rows`.

## Open questions

None.
