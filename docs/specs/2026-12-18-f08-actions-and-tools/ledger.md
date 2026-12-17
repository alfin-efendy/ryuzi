# Ledger: F08 Actions and tools

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

The ticket cells stay `—` until ticket 32 of the docs-restructure-parity-audit plan cuts this family's tickets and names the work ticket of each open row.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | delivered | `tests/tool_loop.rs::print_bash_failures_return_the_measured_results; tests/tool_loop.rs::print_bash_ended_by_a_signal_returns_the_measured_results; src/adapters/input/tui/tests.rs::a_failed_shell_command_is_counted_in_its_collapsed_row` | — |
| R2 | partial | `tests/tool_loop.rs::print_bash_process_control_returns_the_measured_results; src/application/tools/bash.rs::a_timeout_is_cut_to_the_maximum` gap: the reference moves a command to the background at its timeout in some conditions ("Command did not complete within its …s timeout"); nothing records when, and Ryuzi always ends it | — |
| R3 | partial | `tests/tool_loop.rs::print_bash_process_control_returns_the_measured_results` gap: Ryuzi's limit is fixed at 30000 characters and reads neither `BASH_MAX_OUTPUT_LENGTH` nor `bashOutputMaxChars`; nothing records their effect | — |
| R4 | partial | `tests/tool_loop.rs::bg_start_print; tests/terminal_shell.rs::ctrl_b_moves_the_running_bash_process_and_exit_stops_it` gap: `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` is not read and not measured | — |
| R5 | partial | `tests/tool_loop.rs::git_bash_is_installed_where_the_lanes_bash_tool_looks` gap: nothing records the effect of the shell variables or of `disableWindowsBashCommandSplit`, and Ryuzi reads none of them | — |
| R6 | unmeasured | gap: nothing records the diff of a Bash command's files, and Ryuzi shows none | — |
| R7 | partial | `tests/tool_loop.rs::print_denies_a_bash_call_that_needs_approval` gap: the removal-prompt variables are not measured and not read | — |
| R8 | delivered | `tests/tool_loop.rs::print_bash_shapes; tests/tool_loop.rs::print_bash_denies_redirection_targets; tests/tool_loop.rs::print_bash_outside_writes_leave_files_unchanged; tests/terminal_shell.rs::bash_shapes_questions_and_escape` | — |
| R10 | unmeasured | gap: nothing records the PowerShell tool, and Ryuzi has none | — |
| R11 | partial | `tests/tool_loop.rs::print_read_returns_the_measured_results; tests/tool_loop.rs::print_notebook_read_shapes; tests/tool_loop.rs::print_read_error_for_oversized_text` gap: Ryuzi's Read has no `pages` input, and the read limit variables are not measured | — |
| R12 | delivered | `tests/tool_loop.rs::print_edit_input_checks_come_before_the_permission_check; tests/tool_loop.rs::print_edit_and_write_remaining_cases_decide_as_measured; tests/tool_loop.rs::print_edit_of_a_missing_file_fails_unless_old_string_is_empty` | — |
| R13 | delivered | `tests/tool_loop.rs::print_denies_a_write_by_default_and_runs_it_under_accept_edits; tests/tool_loop.rs::print_edit_and_write_remaining_cases_decide_as_measured` | — |
| R14 | partial | `tests/tool_loop.rs::print_glob_returns_the_measured_results; tests/tool_loop.rs::print_glob_returns_the_more_measured_results` gap: the Glob variables are not measured and not read | — |
| R15 | partial | `tests/tool_loop.rs::print_grep_returns_the_measured_results; tests/tool_loop.rs::print_grep_context_and_aliases_follow_the_recording` gap: the ripgrep and native-search variables are not measured and not read | — |
| R16 | delivered | `tests/tool_loop.rs::print_notebook_edit_default_mode; tests/tool_loop.rs::print_notebook_edit_inputs; tests/terminal_shell.rs::notebook_edit_preview_reject_retry_and_accept_edits` | — |
| R17 | unmeasured | gap: nothing records the LSP tool, and Ryuzi has none | — |
| R18 | partial | `tests/tool_loop.rs::print_denies_webfetch_without_a_matching_rule; tests/tool_loop.rs::print_webfetch_follows_only_the_recorded_same_origin_redirects; tests/tool_loop.rs::print_webfetch_limits_the_html_and_helper_excerpts` gap: the WebFetch variables are not measured and not read | — |
| R19 | partial | `tests/tool_loop.rs::print_websearch_needs_explicit_consent_in_every_permission_mode; tests/tool_loop.rs::print_websearch_is_an_isolated_service_request_and_returns_sources` gap: the web search variables are not measured and not read | — |
| R20 | partial | `tests/terminal_questions.rs::question_three_questions; tests/terminal_questions.rs::question_print; tests/terminal_plan.rs::plan_questions` gap: `fixtures/authorization/ask-user-question-digits-120x40.json`, `fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json`, `fixtures/authorization/ask-user-question-other-navigation-120x40.json` and `fixtures/authorization/ask-user-question-stopped-120x40.json` are compared by no test; `askUserQuestionTimeout` and the question variables are not measured | — |
| R21 | unmeasured | gap: nothing in the repository records TodoWrite or its gates, and Ryuzi does not offer it | — |
| R22 | partial | `tests/tool_loop.rs::tool_search_print; tests/tool_loop.rs::tool_search_disabled; tests/tool_loop.rs::tool_search_reopens_in_print` gap: the tool search variables are not measured and not read | — |
| R23 | unmeasured | gap: nothing records `--tools`, and Ryuzi does not accept it | — |
| R24 | unmeasured | gap: nothing records which calls run at the same time or the concurrency variable | — |
| R25 | delivered | `tests/tool_loop.rs::print_conforms_a_tool_uses_input_to_its_schema` | — |
| R26 | partial | `tests/terminal_plan.rs::plan_dialog_no_auto; tests/terminal_plan.rs::plan_dialog_no_auto_outcomes; tests/terminal_plan.rs::plan_dialog_without_plan_file` gap: `fixtures/authorization/plan-header-restore-120x40.json` is compared by no test, and `showClearContextOnPlanAccept` is not measured | — |
| R27 | partial | `tests/terminal_plan.rs::plan_ctrl_g_saves; tests/terminal_plan.rs::plan_ctrl_g_failure; tests/terminal_plan.rs::plan_file_is_named_once_without_creating_the_directory` gap: `plansDirectory` is not measured | — |
| R28 | unmeasured | gap: Ryuzi only parses `--plan-mode-instructions` and `--plan-mode-required`; nothing records their effect or the plan variables | — |
| R29 | delivered | `tests/tool_loop.rs::print_dont_ask_denies_and_bypass_runs_both_calls; tests/tool_loop.rs::print_denies_a_write_by_default_and_runs_it_under_accept_edits; tests/tool_loop.rs::print_default_mode_setting_decides_the_mode_as_measured; tests/tool_loop.rs::print_disallowed_tools_remove_bash_and_plan_mode_asks_as_the_default_mode` | — |
| R30 | partial | `tests/tool_loop.rs::print_disable_bypass_permissions_mode_drops_bypass_as_measured; src/adapters/input/tui/tests/default_footer.rs::disable_drops_bypass_even_after_allow_consent` gap: the bypass variables are not measured and not read | — |
| R31 | partial | `src/adapters/input/tui/tests.rs::shift_tab_cycles_the_modes_without_auto_mode; src/adapters/input/tui/tests.rs::the_shell_starts_in_its_settings_mode_and_the_cycle_leaves_dont_ask` gap: `fixtures/authorization/auto-notice-window-120x40.json` is compared by no test | — |
| R33 | unmeasured | gap: Ryuzi only parses `--inherit-permission-mode`; nothing records its effect | — |
| R34 | unmeasured | gap: Ryuzi only parses `--permission-prompt-tool` and `--permission-prompts`; nothing records their effect | — |
| R35 | partial | `src/adapters/input/tui/tests.rs::a_bash_call_that_needs_approval_asks_and_esc_or_no_denies_it; tests/terminal_shell.rs::command_gutter; tests/terminal_shell.rs::bash_shapes_questions_and_escape` gap: `fixtures/authorization/edit-saved-bash-rule-120x40.json` is compared by no test | — |
| R36 | partial | `src/adapters/input/tui/tests.rs::an_edit_of_an_unread_file_asks_with_its_diff; tests/terminal_shell.rs::notebook_edit_more_prompts_and_rows; tests/terminal_shell.rs::nonbreaking_cells` gap: `fixtures/authorization/edit-prompt-amend-shift-tab-120x40.json` and `fixtures/authorization/notebook-permission-shifttab-120x40.json` are compared by no test | — |
| R37 | partial | `tests/terminal_web_fetch.rs::webfetch_approval_stays_scoped_and_only_choice_two_saves_the_domain; tests/terminal_web_search.rs::websearch_only_sends_the_query_after_approval_and_only_persists_choice_two` gap: `fixtures/authorization/web-prompt-choices-120x40.json` is compared by no test | — |
| R38 | measured | `fixtures/authorization/batch-no-escape-120x40.json; fixtures/authorization/batch-running-interrupt-120x40.json; fixtures/authorization/keys-before-question-120x40.json; fixtures/authorization/question-with-dialog-120x40.json; fixtures/authorization/max-tokens-tool-120x40.json` gap: no test compares Ryuzi with these recordings | — |
| R39 | delivered | `src/application/tools.rs::choice_two_for_a_path_adds_a_working_directory_and_announces_it; src/application/tools.rs::bash_outside_links_and_interactive_calls_ask` | — |
| R40 | delivered | `tests/tool_loop.rs::print_denies_a_bash_call_that_needs_approval; src/application/tools.rs::refusals_the_journal_records` | — |
| R41 | partial | `src/application/tools.rs::refusals_the_journal_records` gap: `fixtures/authorization/subagent-bash-prompt-120x40.json` and `fixtures/authorization/subagent-write-modes-120x40.json` are compared by no test | — |
| R42 | unmeasured | gap: nothing records the waiting frame, the reminder or the dialog timeout, and Ryuzi has none of them | — |
| R44 | unmeasured | gap: nothing records `/diff`, and Ryuzi has no such command | — |
| R45 | partial | `src/adapters/output/journal.rs::rewind_backups_and_records` gap: `fileCheckpointingEnabled` and the checkpoint variables are not measured and not read | — |
| R46 | unmeasured | gap: nothing records the sandbox, and Ryuzi has none; Bash's `dangerouslyDisableSandbox` input is not in Ryuzi's schema | — |
| R47 | unmeasured | gap: Ryuzi keeps `/sandbox` hidden and has no sandbox to show | — |
| R48 | unmeasured | gap: nothing records the `sandbox` subcommands, and Ryuzi has none | — |
| R50 | unmeasured | gap: nothing records the StructuredOutput tool, and Ryuzi has none (f01/R22) | — |
| R51 | measured | `fixtures/background/subagent-offer-print.json` gap: the fixture records only the tool's offer and schema; Ryuzi has no ReportFindings tool | — |
| R52 | measured | `fixtures/background/subagent-offer-print.json` gap: the fixture records only the tool's offer and schema; Ryuzi has no ScheduleWakeup tool | — |
| R53 | unmeasured | gap: nothing records the Cron tools, and Ryuzi has none | — |
| R54 | measured | `fixtures/background/bg-monitor-print.json; fixtures/background/bg-monitor-tty-120x40.json` gap: Ryuzi has no Monitor tool | — |
| R55 | unmeasured | gap: nothing records the worktree tools, and Ryuzi has none | — |
| R56 | measured | `fixtures/background/subagent-offer-print.json` gap: the fixture records only the tool's offer and schema; Ryuzi has no Workflow tool | — |
| R57 | measured | `fixtures/background/list-agents-and-send-message-120x40.json` gap: Ryuzi has no ListAgents, SendMessage or SendFile tool | — |
| R58 | unmeasured | gap: nothing records SubagentHandback, Yield or Poll, and Ryuzi has none | — |
| R59 | unmeasured | gap: nothing records SendUserMessage, SendUserFile or PushNotification, and Ryuzi has none | — |
| R60 | unmeasured | gap: nothing records EndConversation, and Ryuzi has none | — |
| R61 | unmeasured | gap: nothing records WrapUp, and Ryuzi has none | — |
| R62 | unmeasured | gap: nothing records the REPL tool, and Ryuzi has none | — |
| R63 | unmeasured | gap: nothing records the goal tools, and Ryuzi has none | — |
| R64 | unmeasured | gap: nothing records the tool-server resource tools, RefreshMcpTools, ReadWidgetContext or WaitForMcpServers, and Ryuzi has none | — |
| R65 | unmeasured | gap: nothing records propose_skills, and Ryuzi has none | — |
