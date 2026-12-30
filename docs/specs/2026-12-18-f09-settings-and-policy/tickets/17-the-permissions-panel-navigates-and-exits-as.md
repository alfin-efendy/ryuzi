---
id: f09-settings-and-policy/17
type: story
title: "The /permissions panel navigates and exits as recorded"
status: ready-for-agent
blocked_by: []
covers: [R23]
areas: [permissions/panel-navigation]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The /permissions panel navigates and exits as recorded

## Outcome

`/permissions` moves across its five tabs, focuses the list and the search field, and leaves the screen as the two recordings show. Demo path: open the panel, press the keys of each recorded case, compare each frame, then run `/exit` after the panel and compare the last screen and the files.

## Why

`permissions-panel-navigation-120x40.json` and `permissions-panel-exit-resume-120x40.json` are compared by no test. Spec: f09-settings-and-policy R23.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The panel, `/status`, the detailed view (Ctrl+O) and the resume hint of `/exit` exist.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the cases `no-auto-disabled`, `no-auto-haiku`, `focus-and-search`, `project-bash-deny-file`, `project-bash-deny-cli` and `rule-order` of `tests/fixtures/settings/permissions-panel-navigation-120x40.json`, when the keys of the case are pressed (the two runs of a case each with their own keys), then each frame's rows, inverse spans, marked row and footer equal the fixture's:
  - the panel opens on Allow with no Auto mode tab, and Right and Tab walk Ask, Deny, Workspace, Recently blocked and back to Allow (the screens of `screens.noAuto`, with `Left` wrapping back to Recently blocked);
  - `focus-and-search` moves list focus across tabs, searches Deny for `RULE_NO_MATCH`, and clearing the unmatched search selects `Add a new rule…` again;
  - in `project-bash-deny-file` and `project-bash-deny-cli` the Deny list shows `Bash(echo DENY_MARKER)` and its marked row follows the Down keys, except for the `PowerShell` row named in the edge cases;
  - in `rule-order` the Allow list shows the six rules in the order `Read(SORT_a)`, `Read(SORT_z)`, `Read(SORT_Z)`, `Read(SORT-A)`, `Read(SORT-a)`, `Read(SORT.A)`, and the user file keeps its seeded order.
  Verify: a test at the shell seam compares the screens of each case with the fixture.
- [ ] AC2 Given the six cases of `tests/fixtures/settings/permissions-panel-exit-resume-120x40.json` (`exit-allow`, `exit-search`, `exit-ctrlo`, `exit-add-rule`, `exit-status` and `exit-unknown`), when `/exit` is submitted after the case's keys, then the screen before the exit equals the fixture's `beforeExit` screen, the screen after it is `blank` for `exit-allow`, `exit-search`, `exit-ctrlo` and `exit-status`, and for `exit-add-rule` and `exit-unknown` it is the resume hint, whose second row is `ryuzi --model claude-opus-5-5 --resume {uuid}` with the Session's id; the history file holds the lines of the case's `history`, the Session's transcript file exists only where the case names one, the process exits 0, and only `exit-add-rule` writes a settings file, `.ryuzi/settings.local.json` with `Read(EXIT_RULE)` under `permissions.allow`. Verify: a test at the shell seam compares the screens, reads the history, the transcript path and the settings files after the run, and checks the exit status.
- [ ] AC3 The comparison of AC1 and AC2 treats Ryuzi's names as the recording's: `Claude Code` is `Ryuzi` (ADR 0003), `.claude` is `.ryuzi` (ADR 0005), `CLAUDE_CONFIG_DIR` is `RYUZI_CONFIG_DIR` (ADR 0004), and the first word `claude` of the resume row is `ryuzi` (the product name changes the row's text, not its form). Rows that name the product, its version or the Model's plan (the banner) are not compared. Verify: the test names each substitution it applies.
- [ ] AC4 The ledger row of R23 in `ledger.md` reads `delivered`, names the new tests in its proof cell, has no gap text and keeps `f09-settings-and-policy/17` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out. The history file, the transcript and the settings files are read after the run (AS4).

## Edge cases to pin

- The two runs of `focus-and-search`, `no-auto-*` and `project-bash-deny-*` use different key sequences, so each run is replayed with its own keys. Run 2 of `focus-and-search` ended by harness termination, so its exit is not compared.
- A Bash deny also lists a `PowerShell` row in the Deny list of the recording (row 37 of `screens.projectBashDeny`, and `denyRule2`). Ryuzi has no PowerShell tool yet (f08-actions-and-tools/11), and the recording does not say what produces that row, so the test leaves it out: the Deny list is compared without it, and the Down keys that would reach it are compared up to the Bash row.
- The ordering of `rule-order` is not code-point order (`SORT_z` comes before `SORT-A`). The test takes the recorded order as the oracle.

## Scope

Owns: permissions/panel-navigation.
Touches shared: none.
Out of scope: the list of recently blocked actions, which waits for auto mode (30), the panel's adds and deletes (18), and the Workspace tab's adds (22).

## Hints (may be stale)

Several frames name another fixture: `permissions-panel-120x40.json`, `permissions-panel-flows-120x40.json` and `authorization/turn-keys-120x40.json` give the rows that the navigation fixture refers to with "as in". The existing panel tests are in `apps/cli/src/adapters/input/tui/tests/panel.rs`.

## Open questions

None.
