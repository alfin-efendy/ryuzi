---
id: f09-settings-and-policy/08
type: story
title: "The Settings Error dialog matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R12]
areas: [settings/errors-dialog]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The Settings Error dialog matches its recordings

## Outcome

The Settings Error dialog draws and acts as the three recordings of it show, at 120x40, and its second form, Settings Warning, draws and acts as recorded. Demo path: start the shell with an invalid project file and compare the dialog with the recordings.

## Why

The fixtures `settings-error-digits-120x40.json`, `settings-schema-error-dialog.json` and `dialog-wide-settings-120x40.json` (all in `tests/fixtures/terminal/`) are compared by no test. Fix for a wrong-typed value is not recorded (`settings-schema-error-dialog.json`: "Not measured: Fix with the assistant for a schema error"). Spec: f09-settings-and-policy R12.

The dialog has a second form that no recording holds. Its title is `Settings Warning`, and its choices stand in another order: Continue, Fix, Exit (`chunk-pvzsm34x.js`). It is drawn for problems that skip no whole file, such as a hook that did not load. Its hint says "The values listed above were skipped; the rest of the file is in effect." or that values were "replaced with their restrictive reading" (the same chunk, and the strings of 2.1.358).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 A fixture records the reference's Fix choice for a value the schema refuses (a project file that holds `{"model": 42}`), through the stock harness (a terminal against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home). It records the problem row, the line of the submitted prompt that names the file and its problem, and the requests. A second fixture records the Settings Warning form for each problem that brings it up in 2.1.358: a hook that does not load, a mistyped permission rule and a value that is read restrictively, each with Enter, each digit and Escape, and with a second file that is skipped whole. Verify: manual: the fixture exists in `tests/fixtures/terminal/`, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the shell started in a trusted workspace whose project file is invalid, when the dialog is open, then rows 1, 2, 4, 5, 7, 9, 10, 11 and 13 (numbered as in the fixtures) equal `dialog.rows` of `tests/fixtures/terminal/settings-schema-error-dialog.json` and of `settings-error-digits-120x40.json`: the title `Settings Error`, the path of `{workspace}\.ryuzi\settings.json` (ADR 0005), the problem row `└ {problem}`, the hint `Files with errors are skipped entirely, not just the invalid settings.`, the choices `1. Fix with Ryuzi`, `2. Exit and fix manually` and `3. Continue without these settings`, and `Enter to confirm · Esc to cancel`. The product name is `Ryuzi` (ADR 0003). Verify: a test at the shell seam compares those rows.
- [ ] AC3 Given the digits `1`, `2` and `3` on the dialog, then each acts at once, without Enter. `2` exits with code 1 and leaves the dialog on the main screen. `3` closes the dialog to an empty composer with no request. `1` closes it and submits one prompt that holds the line `- Settings ({path}): {problem}` for the file, with `Invalid or malformed JSON` and without line and column as `settings-error-digits-120x40.json` records. The rest of the prompt's wording is Ryuzi's own (ADR 0025, ADR 0079): the test compares the line and the facts it carries, not the prose. Ryuzi sends one request, because it sends no title request (ADR 0007). The settings files stay unchanged in all three. Verify: a test at the shell seam compares `settings-error-digits-120x40.json` for those rows, exit codes, request counts and files. The frames outside the dialog (the header rows, the footer row and the auto-mode notice) are F02's and F08's, and are not compared here.
- [ ] AC4 Given Esc on the dialog, then the process exits with code 1 and the dialog stays on the main screen with the cursor visible, as `settings-schema-error-dialog.json` records. Given an untrusted workspace, then the trust dialog comes first, accepting it records trust before the Settings Error dialog is shown, and leaving that dialog with Exit or Esc keeps the trust. Declining trust never shows the Settings Error dialog. Verify: a test at the shell seam compares the `launches` entries of that fixture.
- [ ] AC5 Given a project path that holds 60 double-width characters (`漢`) after `ws-a`, as the two cases of `dialog-wide-settings-120x40.json` give it, when the dialog is open, then row 4 holds 84 path characters and row 5 holds the rest, ending with `.ryuzi\settings.json`, with the wrap and the empty cells of the fixture, and Esc exits as in AC4. Verify: a test at the shell seam compares the fixture.
- [ ] AC6 Given the fixture of AC1, then the Fix prompt for a wrong-typed value holds the line that the recording shows, with `model` in the problem and without the file's line and column. Verify: a test at the shell seam compares the fixture of AC1.
- [ ] AC7 Given each problem of the second fixture, then the dialog has the recorded title, text and order of choices, each choice acts as recorded, and the rest of the file is in force when the recording says so. Given a file that is skipped whole beside it, then the form is the recorded one. Verify: a test at the shell seam compares the fixture.
- [ ] AC8 The ledger row of R12 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: settings/errors-dialog.
Touches shared: none.
Out of scope: The print notice (07). The composer after Continue, and its header, footer and notices (F02, F08).

## Hints (may be stale)

The test `invalid_project_settings_dialog_fix_with_ryuzi` in `apps/cli/tests/terminal_shell.rs` asserts the prompt's problem line with `(line 2, column 1)`. The recorded prompt line has no line and column, so that test changes with AC3. The dialog's problem row keeps the line and column of a syntax error (`Invalid or malformed JSON (line 3, column 1)` in the digits fixture).

## Open questions

None.
