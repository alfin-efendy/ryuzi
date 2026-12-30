# Verification: F09 Settings and policy

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository. The first author left no report.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (140 quotes) was searched as fixed text in the chunk it names, and its words counted.
- Every proof of `ledger.md` was looked up: each `<file>.rs::<function>` as a `fn` in that file (69 distinct tests), and each fixture path as a file of `tests/fixtures/`. Each fixture that a gap calls "compared by no test" was searched for by name in `apps/cli/src/` and `crates/ryuzi-engine/src/` and `apps/cli/tests/`.
- Each cited test was read far enough to see what it compares: the fixture it loads, or the behaviour it asserts.
- The rows below were then read one by one against the reference and the code.

## Rows checked

33 requirement rows, and the evidence quotes of the surface list.

| Row | Checked against | Result |
|---|---|---|
| R1 | `chunk-3j5m6x2e.js`: the five source names; `apps/cli/tests/print.rs::print_reads_the_user_model_from_ryuzi_in_home_without_a_profile_override` loads `user-settings-home-print.json` | matches |
| R2 | `crates/ryuzi-engine/src/adapters/output/profile.rs`: `RYUZI_CONFIG_DIR` read with no empty-value refusal | matches |
| R3 | `apps/cli/tests/tool_loop.rs::print_settings_rules_decide_the_call_as_measured` (three rule fixtures); `apps/cli/tests/print/stop.rs::trusted_sources_run_in_order` (hooks of user, project and local in order) | matches |
| R4 | `apps/cli/tests/print.rs::print_project_env_replaces_the_process_value` (`projectEnvOverProcess`) | matches |
| R5 | `apps/cli/src/adapters/input/cli.rs`: `--settings` and `--managed-settings` accepted only when the value turns bypass mode off; `setting-sources-print.json` used by no test | matches |
| R6 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: `--setting-sources` appears in help only | matches |
| R7 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: `--safe-mode` and `RYUZI_SAFE_MODE` appear in help only | matches |
| R8 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: `--restricted` appears in help only | matches |
| R9 | the two proofs | mismatch 1 |
| R10 | `apps/cli/src/` and `crates/ryuzi-engine/src/`, `apps/cli/tests/`: no "did not load" notice; the four print fixtures used by no test | matches |
| R11 | `crates/ryuzi-engine/src/adapters/output/settings.rs::a_truncated_object_fails_at_line_2_column_1` | matches |
| R12 | `apps/cli/tests/terminal_shell.rs`: both dialog tests load `invalid-project-settings-dialog.json`; the three named fixtures used by no test | matches |
| R13 | `crates/ryuzi-engine/src/adapters/output/settings.rs::a_rewritten_settings_file_takes_the_comparators_key_order` loads `settings-key-order-and-detailed-view-120x40.json` | matches |
| R14 | `crates/ryuzi-engine/src/adapters/output/git_ignore.rs::the_rule_is_appended_once` writes `**/.ryuzi/settings.local.json` | matches |
| R15 | `chunk-jr8btpsj.js`; `apps/cli/tests/tool_loop.rs::tool_search_print_cannot_answer_an_ask_rule` | matches |
| R16 | `apps/cli/tests/tool_loop.rs::print_bash_unrelated_rules` runs the `u-` cases of `bash-shapes-follow-ups-print.json`; `permission-rule-forms-more-print.json` used by no test | matches |
| R17 | `apps/cli/tests/tool_loop.rs::print_searches_leave_out_what_a_read_deny_rule_denies` loads `searches-under-read-deny-print.json` | matches |
| R18 | evidence quote; `apps/cli/tests/tool_loop.rs::print_webfetch_applies_the_domain_rule_fixtures_before_transport` loads both domain fixtures | mismatch 2 |
| R19 | `apps/cli/tests/tool_loop.rs::print_runs_a_bash_call_its_allowed_tools_rule_allows` | matches |
| R20 | evidence quotes; `apps/cli/src/` and `crates/ryuzi-engine/src/`: no "never matches" warning | mismatch 3 |
| R21 | `chunk-7azygd57.js`: `CLAUDE_CODE_HIDE_SETTINGS_HINT` turns the hint off; `apps/cli/src/` and `crates/ryuzi-engine/src/`: no hint and no variable | matches |
| R22 | `apps/cli/src/adapters/input/tui/tests.rs::choice_two_saves_the_measured_two_word_bash_prefix` compares the rule words and rows of `prompt-choice-wrap-120x40-80x24.json` | matches |
| R23 | `apps/cli/src/adapters/input/tui/tests/panel.rs`: the four tests open, cycle, search and sort the panel | matches |
| R25 | evidence quote | mismatch 4 |
| R28 | surface quote of `parentSettingsBehavior` | mismatch 5 |
| R29 | evidence quote of `policyHelpers` | mismatch 6 |
| R35 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no lock-wait variable | matches |
| R39 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no `localSettingsSeenGitTracked` record; the fixture names it as the reference's own state key | matches |
| R42 | `apps/cli/tests/terminal_context.rs::additional_directories_settings` | mismatch 7 |
| R43 | the three proofs | mismatch 8 |
| R44 | `apps/cli/src/adapters/input/tui/tests/panel.rs` | mismatch 9 |
| R45 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: neither key is read | matches |
| R47 | `chunk-apeq4vjx.js`: the `local` `/config` with `aliases:["settings"]` and `supportsNonInteractive:!0`; the composer lists `/config` | matches |

## Mismatches and fixes

1. **R9 proof.** `apps/cli/tests/cli_doctor.rs::invalid_user_settings_are_a_problem_and_nothing_identifying_is_printed` checks the `doctor` report of an invalid file, not a run that skips the file. Fixed: the proof is removed; the settings reader's unit test stays, and the gap is unchanged.
2. **R18 evidence.** The quote `c.allow=f.map((_)=>'WebFetch(domain:${_})')` is not in the chunk as written (the reference writes a backtick), and it builds the sandbox's allow list, not the rule match. Fixed: `chunk-1p5983y6.js`, the domain-rule match `function u_(e,o){if(!e.startsWith("domain:")`, cut before its `||` so that the table keeps its columns.
3. **R20 evidence.** Both quotes held a `'` where the reference writes a backtick. Fixed in `spec.md` and in the two surface rows: each quote ends before the backtick.
4. **R25 evidence.** The quote began with a `'` for a backtick. Fixed in `spec.md` and in the surface row: it starts at `Couldn't save`.
5. **`parentSettingsBehavior` evidence.** Same fault. Fixed: the quote ends at `.describe(`.
6. **R29 and `policyHelpers` evidence.** Same fault. Fixed in `spec.md` and in the surface row: the quote ends at `.describe(`.
7. **R42 gap.** The ledger said the start-up question of `--add-dir` and its No are compared by no test. `apps/cli/tests/terminal_context.rs::additional_directories_settings` compares every case of `additional-directories-settings-120x40.json` but `adddir-no-48`, the wrapping under a 48-character root. Fixed: the gap names that case only. The two `--add-dir` proofs of R43 (mismatch 8) moved here.
8. **R43 proofs.** `apps/cli/src/adapters/input/tui/view.rs::the_add_directory_dialog_asks_about_the_folder` draws the start-up question of `--add-dir`, and `apps/cli/tests/stream_json.rs::stream_json_print_add_dir_access` runs `--add-dir` in print mode; neither is `/add-dir`. Fixed: both moved to R42, and R43 cites the `/add-dir` tests of `apps/cli/src/adapters/input/tui/tests/panel.rs` (the trust question and choice 1, choice 2 remembering the folder, and the refusals).
9. **R44 proof.** Only a path-completion test was cited. Fixed: `the_workspace_tab_adds_and_removes_a_folder_for_the_session` is added. The empty-path refusal stays the gap: `apps/cli/src/` and `crates/ryuzi-engine/src/` has no `Give a directory path.`.
10. **`Started without --add-dir` evidence.** Same backtick fault. Fixed: the quote starts at `Started without --add-dir`.

No row changed its scope or its owner, and no state changed.

## Boundary items

The family was checked against the ownership rules of the run (merged at `224cef4e`, with product-parity D45 and D46) and against the drafts of 08 to 14, read with `git show`.

- **Root options.** The run's rule gives every root option to F01, while the approved F01 surface list takes only 14 and leaves "the other root options" to other families. F09 keeps its 11 root options (spec D4), which are in no other family's list. Should own them: F09, unless the orchestrator moves every root option to F01.
- **`--bare`.** Spec D4 leaves it to F10, and the F07 draft names F04. It is in no surface list read. Should own it: F01 by the run's rule.
- **`permissions.defaultMode`, `permissions.disableBypassPermissionsMode`, `permissions.disableAutoMode`, `permissions.denyInsteadOfPrompting`.** Spec D2 gives them to F08. The F08 draft lists `skipDangerousModePermissionPrompt` and the top-level `disableAutoMode`, but not these four members of `permissions`. Should own them: F08.
- **`allowedMcpServers`, `allowedMarketplaces`, `availableModels`.** Managed lists of one feature's items (spec D3). Should own them: F11, F10 and F04.
- **`/status`.** F04, which lists it.
- **`/cd`.** Left by the completeness note to "the family of the working directory's change"; no draft lists it. Should own it: F07.
- **The register rows of other subjects** (spec D9): the status line, `/vim` and output styles, `/status`, `/cost`, the Model origin notice and the detailed view. Should own them: F02, F10, F04.
