---
id: f09-settings-and-policy/21
type: story
title: "/add-dir matches its lifecycle and digit recordings"
status: ready-for-agent
blocked_by: []
covers: [R43]
areas: [directories/add-dir-command]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: /add-dir matches its lifecycle and digit recordings

## Outcome

`/add-dir` follows the lifecycle and digit recordings: the digits of its dialog, the request that follows each answer, the notices for a folder that is already a working directory or inside the workspace, the failed save and the path completion. Demo path: run each case of the two fixtures below and compare the frames, the files and the request that follows.

## Why

`add-dir-lifecycle-120x40-and-print.json` and `add-dir-confirm-digits-120x40.json` are compared by no test. The ledger's gap also names an unmeasured environment update after a grant to a folder that is already a working directory. That part is not this ticket's: `/add-dir` refuses such a folder with a notice and no grant (case `add-dir-existing-direct`), and the update after a repeated grant at a permission prompt belongs to f07-context-and-memory/14. The update after a first grant by `/add-dir` is recorded (`turnSession`, `turnRemember`) and compared here. Spec: f09-settings-and-policy R43.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). `/add-dir`, its dialogs, the path form, the settings port and the environment update builder exist.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the three cases of `tests/fixtures/settings/add-dir-confirm-digits-120x40.json` (digits 1, 2 and 3 on the dialog `Add directory to workspace`, in `acceptEdits` mode), when the digit is pressed, then the dialog closes at once and:
  - digit 1 adds the folder for the Session: row 7 reads `  ⎿  Added {home}\extraA as a working directory for this session ·` and row 8 `     /permissions to manage`, and no file is written;
  - digit 2 adds it and saves it: rows 7 and 8 read `Added {home}\extraA as a working directory and saved to local` and `settings · /permissions to manage`, the local settings file holds `{"permissions": {"additionalDirectories": ["{home}\\extraA"]}}` as in `add-dir-120x40-and-print.json#/cases/1/writes/local`, and the home git-excludes file holds `**/.ryuzi/settings.local.json` and LF;
  - digit 3 adds nothing: row 7 reads `Did not add {home}\extraA as a working directory.`, no file is written;
  - in every case the composer is empty on row 37, the footer on row 39 is `  ⏵⏵ accept edits on (shift+tab to cycle)`, and no request reaches the Provider.
  Verify: a test at the shell seam presses each digit and compares the rows, the files and the request count with the fixture, after `.claude` becomes `.ryuzi` (ADR 0005) and `Claude Code` becomes `Ryuzi` (ADR 0003) in the dialog's rows.
- [ ] AC2 Given the four cases `add-dir-wire-empty-c1`, `add-dir-wire-empty-c2`, `add-dir-wire-turn-c1` and `add-dir-wire-turn-c2` of `tests/fixtures/settings/add-dir-lifecycle-120x40-and-print.json`, when the keys of the case's steps are pressed (the trust answer `Yes, add it`, then digit 1 or 2 of the question, then the prompt `AFTER_ADD_PROMPT`), then:
  - the screens `trust`, `question`, `emptySession` or `emptyRemember` or `turnSession` or `turnRemember`, and `resume` equal Ryuzi's rows;
  - the local settings file is written only in the two cases with digit 2, with the recorded bytes, and not otherwise;
  - the main request that carries `AFTER_ADD_PROMPT` has the recorded roles in order, the recorded block order, and the recorded functional blocks: the command block `<command-name>/add-dir</command-name>` with its `<command-message>` and `<command-args>{home}\extraA</command-args>` lines (the second and third lines are indented by 12 spaces, as recorded), and the block `<local-command-stdout>` followed by the sentence of AC1 for the digit, then LF;
  - in the first Turn the environment names the folder on the two lines of `fixtures/context/environment-git-add-dir-print.json#/cases/2/environmentLines/2` and the line after it, with ` - ` before `Additional` and `{home}\extraA` as the path; after a completed Turn (cases `turn-c1` and `turn-c2`) the request ends with one system message of one text block that names the folder, with a cache marker, in the text of `fixtures/sessions/print-reopen-environment-update.json#/updateMessage/texts/additionalDirectoryAdded` (ADR 0048: it is announced once);
  - a digit pressed at the trust question does nothing (run 1 of `wire-empty-c1`, screens `trust` and `trustDigit`): the question stays open, no request is sent, no file is written;
  - declining the trust question (run 1 of `wire-turn-c1`, screens `turnPending` and `turnDeclined`) adds nothing, and the next prompt is sent as `1AFTER_ADD_PROMPT` with no update.
  The test does not compare the character counts, the system prompt, the tool definitions, the title request, the caveat block's wording or the environment's other text: they are longer prose sent to the Provider or belong to other families (ADR 0025). It checks that the caveat block `<local-command-caveat>` stands in the recorded place and that its text tells the Model not to answer the command's messages.
  Verify: a test at the shell seam with the mock Provider, which records the request bodies, runs the four cases and compares the parts above. Run 2 is the clean measurement of `wire-empty-c1` and `wire-turn-c1`; the two cases with digit 2 agree in both runs until the exit.
- [ ] AC3 Given the cases `add-dir-existing-direct`, `add-dir-existing-bare`, `add-dir-inside-direct`, `add-dir-inside-bare` and `add-dir-save-failure`, then:
  - for a folder that is already a working directory, the transcript shows the recorded notice (`existingDirect`; `existingBare`, `existingEsc`), with no question, no settings change and no request; the bare form keeps its error under the field;
  - for a folder inside the workspace (`{home}\ws\sub`), the transcript shows the recorded notice without a trust or choice dialog (`insideDirect`, `insideBare`), no settings file changes, no alias is needed, and the first environment has no `Additional working directories` line and no update;
  - when the local settings file is held open for reading only (`FILE_SHARE_READ`, which the test makes with `OpenOptionsExt::share_mode`) and digit 2 is chosen, the warning is the one of `saveOutcome` (its first sentence `Added {home}\extraA as a working directory.` and the guidance that names `~\ws\.ryuzi\settings.local.json` and `/permissions`), the file keeps `{}`, and the next request carries the recorded stdout block.
  Verify: a test at the shell seam compares the screens and the files; the warning's rows are compared as joined text, because the product name changes the wrap.
- [ ] AC4 Given the cases `add-dir-completion-many` and `add-dir-completion-width`, when the keys of the case are typed without submitting, then the screens `manyMatches`, `matchDown`, `matchUp`, `matchWrap`, `matchTab`, `nestedMatch`, `fileMatch`, `asciiCompletion`, `asciiInserted`, `wideCompletion` and `wideInserted` equal Ryuzi's rows: the list offers `sub-b/` and `inner/` and no file, a name too long for the row keeps 31 `a` characters before `_COMPLETE_END/` and a wide name 17 wide characters before `_WIDE_END/`. Verify: a test at the shell seam compares the screens. The screen `wideAfterClear` is not compared, because the recording's second draft still holds part of the first name.
- [ ] AC5 The ledger row of R43 in `ledger.md` reads `delivered`, names the new tests in its proof cell, has no gap text and keeps `f09-settings-and-policy/21` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out. Request bodies come from the mock Provider. The recordings' probe roots are 69 to 76 characters long; the test makes each with `Probe::dir_of_length` and the length that the case names.

## Edge cases to pin

- The three launches that the recording ended by harness termination (`expected.exit` of the fixture, among them run 1 of `existing-bare` and of `wire-empty-c1`) have no recorded exit status, so no test compares one.
- The recording of `wire-empty-c2` differs between its two runs at exit, so only the frames and files before the exit are compared.
- Not compared, because the recordings do not establish them: later reuse of the session alias, persistence after a restart, and the execution of a child folder's contributions.

## Scope

Owns: directories/add-dir-command.
Touches shared: none.
Out of scope: the Workspace tab (22), the start-up question (20), the print refusal's stdout, stderr, exit status and request count (delivered by `print_refuses_the_add_dir_command`), and three recorded effects that no row of the spec names, which are not built here: the session alias file `{profile}\projects\{homeKey}-extraA\.session-aliases`, the six-record session journal of a refused print run, and the contributions of a folder inside the workspace (`sub-agent`, `sub-skill` and `sub-cmd` in the slash menu, the mention list and the environment, cases `insideSlash`, `insideMention`).

## Hints (may be stale)

The existing tests are `add_dir_asks_trust_then_adds_the_folder_for_the_session`, `add_dir_remembers_the_folder_in_the_local_settings`, `add_dir_refuses_a_missing_path_a_file_and_the_working_directory`, `add_dir_refuses_a_folder_already_added_or_inside_a_working_directory` and `add_dir_declined_or_cancelled_adds_nothing` in `apps/cli/src/adapters/input/tui/tests/panel.rs`, and `the_shell_environment_names_the_settings_and_accepted_add_dir_folders` in `apps/cli/tests/terminal_context.rs`. The dialog's rows come from `add-dir-120x40-and-print.json`, `screens.addDialog.rows`.

## Open questions

None.
