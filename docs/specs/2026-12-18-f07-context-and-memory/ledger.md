# Ledger: F07 Context and memory

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

Each open row names the work ticket that closes it, from [the ticket set](tickets/00-epic.md). A row delivered before the plan has no ticket cell, because ticket 01 of the set records it. A row delivered later names the ticket that delivered it.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | delivered | `apps/cli/tests/context.rs::instruction_files_follow_the_comparators_layouts; apps/cli/tests/context.rs::ancestor_local_and_user_sources_load_in_the_comparators_order; apps/cli/tests/terminal_context.rs::the_shell_sends_the_context_and_draws_a_loaded_row_after_a_read` | — |
| R2 | delivered | `apps/cli/tests/context.rs::imports_and_rules_follow_the_comparators_rules; apps/cli/tests/context.rs::a_read_attaches_a_child_folders_agents_md_and_a_matching_scoped_rule` | — |
| R3 | delivered | `apps/cli/tests/context.rs::imports_and_rules_follow_the_comparators_rules; apps/cli/tests/context.rs::import_paths_code_and_cycles_follow_the_comparator` | — |
| R4 | partial | `apps/cli/tests/terminal_context.rs::the_imports_dialog_asks_once_and_keeps_the_answer; apps/cli/tests/terminal_context.rs::the_imports_dialog_lists_many_imports_and_a_rules_files; apps/cli/tests/terminal_context.rs::the_imports_dialog_is_not_shown_without_a_project_import_to_approve` gap: what the dialog shows in place of the reference's security link is an open owner question, and the cases of `tests/fixtures/context/external-imports-dialog-more-120x40.json` (a tool server notice first, a symbolic link target, a failed save and the prompt again at the next start) are compared by no test | f07-context-and-memory/02 |
| R5 | partial | `apps/cli/tests/context.rs::a_read_attaches_a_child_folders_agents_md_and_a_matching_scoped_rule; apps/cli/tests/terminal_context.rs::the_shell_sends_the_context_and_draws_a_loaded_row_after_a_read` gap: the `Edit` and `Write` triggers, the absence after `Grep` and `Glob` and the single copy after a repeated read (`tests/fixtures/context/child-instructions-after-tools-print.json`), and the session-naming request without instruction text (`tests/fixtures/context/instruction-title-order-120x40.json`) are compared by no test | f07-context-and-memory/03 |
| R6 | delivered | `apps/cli/tests/context.rs::instruction_files_follow_the_comparators_layouts; apps/cli/tests/context.rs::ancestor_local_and_user_sources_load_in_the_comparators_order` | — |
| R7 | partial | `apps/cli/tests/context.rs::the_environment_names_the_repository_and_added_directories` gap: Ryuzi parses `--instruction-dirs` and loads nothing from it | f07-context-and-memory/04 |
| R8 | unmeasured | gap: nothing records `claudeMdExcludes`; Ryuzi lists the key in its key order only | f07-context-and-memory/05 |
| R9 | unmeasured | gap: nothing records the managed `claudeMd` value; Ryuzi reads no managed settings file | f07-context-and-memory/06 |
| R10 | unmeasured | gap: nothing records the instruction size warning, and Ryuzi writes none | f07-context-and-memory/07 |
| R11 | delivered | `apps/cli/tests/context.rs::each_workspace_sends_only_its_own_context` | — |
| R12 | delivered | `apps/cli/tests/context.rs::the_system_field_has_three_blocks_and_the_options_join_as_measured` | — |
| R13 | delivered | `apps/cli/tests/context.rs::the_system_field_has_three_blocks_and_the_options_join_as_measured` | — |
| R14 | delivered | `apps/cli/tests/context.rs::the_system_field_has_three_blocks_and_the_options_join_as_measured` | — |
| R15 | partial | `apps/cli/tests/context.rs::the_system_field_has_three_blocks_and_the_options_join_as_measured` gap: the read errors of a directory and a locked file, the empty argument, CRLF and a byte order mark (`tests/fixtures/context/system-prompt-file-inputs-print.json`) are compared by no test | f07-context-and-memory/08 |
| R16 | unmeasured | gap: nothing records `--exclude-dynamic-system-prompt-sections`; Ryuzi shows it in help only | f07-context-and-memory/09 |
| R17 | unmeasured | gap: nothing records `--system-prompt-snapshot`; Ryuzi shows it in help only and keeps no snapshot | f07-context-and-memory/10 |
| R18 | unmeasured | gap: nothing records `--append-subagent-system-prompt`; Ryuzi parses the hidden options and appends nothing | f07-context-and-memory/11 |
| R19 | unmeasured | gap: nothing records `includeGitInstructions` or its switch; Ryuzi reads neither | f07-context-and-memory/12 |
| R20 | delivered | `apps/cli/tests/context.rs::the_environment_names_the_repository_and_added_directories; apps/cli/tests/context.rs::the_environment_names_the_working_directories_the_settings_and_add_dir_add; apps/cli/tests/terminal_context.rs::the_shell_environment_names_the_settings_and_accepted_add_dir_folders` | — |
| R21 | delivered | `apps/cli/tests/context.rs::the_environment_names_the_repository_and_added_directories; apps/cli/tests/context.rs::a_mention_comes_before_the_instruction_and_git_reminders` | — |
| R22 | measured | `tests/fixtures/sessions/print-reopen-environment-update.json` gap: Ryuzi sends no environment update when a Session reopens in another working directory (ADR 0048) | f07-context-and-memory/13 |
| R23 | delivered | `apps/cli/tests/context.rs::the_prompt_source_does_not_move_the_reminders; apps/cli/tests/context.rs::the_attribution_reminder_goes_only_with_the_bash_tool` | — |
| R24 | delivered | `apps/cli/tests/context.rs::a_mentioned_file_is_attached_as_a_read; apps/cli/tests/context.rs::print_mode_mentions_attach_what_the_comparator_attaches; apps/cli/tests/terminal_discovery.rs::a_submitted_mention_attaches_the_file_outside_and_inside_git; apps/cli/tests/terminal_discovery.rs::a_submitted_mention_of_a_binary_large_empty_or_missing_file` | — |
| R25 | partial | `apps/cli/tests/context.rs::stream_json_records_attach_their_mentions; apps/cli/tests/terminal_discovery.rs::a_submitted_mention_of_a_folder_a_line_range_a_spaced_path_and_an_outside_file` gap: the byte and token limits, the range forms and the replay after `-c` of `tests/fixtures/context/file-mentions-more-print.json` are compared by no test that names the fixture | f07-context-and-memory/15 |
| R26 | unmeasured | gap: nothing records the two switches; Ryuzi reads neither | f07-context-and-memory/16 |
| R27 | unmeasured | gap: nothing records the token usage attachment; Ryuzi sends none | f07-context-and-memory/17 |
| R28 | partial | `apps/cli/tests/context.rs::cache_markers_and_fork_history_survive_resume_fork_and_continue` gap: the marker of a tool loop, of an empty stream-json record (`(no content)`) and of the two switches that move it (`tests/fixtures/context/message-cache-marker-print.json`) is compared by no test | f07-context-and-memory/18 |
| R29 | measured | `tests/fixtures/context/message-cache-marker-print.json; tests/fixtures/context/cache-family-switches-print.json` gap: Ryuzi offers no switch that turns prompt caching off, and its name under ADR 0004 is an open owner question | f07-context-and-memory/19 |
| R30 | unmeasured | gap: nothing records the cache lifetime choice; Ryuzi reads none of its settings or variables | f07-context-and-memory/20 |
| R31 | measured | `tests/fixtures/context/resume-model-attribution-print.json` gap: no test compares Ryuzi with the fixture | f07-context-and-memory/21 |
| R32 | partial | `apps/cli/tests/terminal_compaction.rs::memory_lists_only_loaded_sources_and_closes_without_dispatch; apps/cli/tests/terminal_compaction.rs::long_memory_files_scroll_without_changing_the_source` gap: the auto-memory switch and the folder row, which ADR 0055 omits until the owner changes it, and the empty-workspace panel of `tests/fixtures/context/memory-panel-empty-120x40.json` | f07-context-and-memory/22 |
| R33 | measured | `tests/fixtures/context/memory-panel-empty-120x40.json` gap: Ryuzi opens no editor; ADR 0055 omits editing until the owner changes it | f07-context-and-memory/29 |
| R34 | delivered | `apps/cli/tests/terminal_compaction.rs::context_counts_only_loaded_files_without_entering_a_turn; apps/cli/tests/terminal_compaction.rs::context_preserves_conversation_roles_without_local_commands` | — |
| R35 | delivered | `apps/cli/tests/terminal_compaction.rs::compact_changes_future_requests_and_survives_a_restart; apps/cli/tests/terminal_compaction.rs::an_incomplete_summary_leaves_the_original_history_intact` | — |
| R36 | partial | `apps/cli/tests/terminal_compaction.rs::empty_compaction_is_local_and_does_not_create_a_summary; apps/cli/tests/terminal_compaction.rs::an_incomplete_summary_leaves_the_original_history_intact` gap: the reference's messages for too little conversation and for a failed summary are not recorded, and Ryuzi reads no compaction switch | f07-context-and-memory/23 |
| R37 | unmeasured | gap: nothing records automatic compaction; Ryuzi has none | f07-context-and-memory/24 |
| R38 | unmeasured | gap: nothing records `/autocompact` or `--autocompact`; Ryuzi lists the command and shows the option in help only | f07-context-and-memory/25 |
| R39 | unmeasured | gap: nothing records idle compaction; Ryuzi has none | f07-context-and-memory/26 |
| R40 | unmeasured | gap: nothing records the background summary; Ryuzi has none | f07-context-and-memory/27 |
| R42 | measured | `tests/fixtures/context/workspace-isolation-print.json; tests/fixtures/context/system-prompt-options-print.json` gap: the fixtures record only where the auto-memory folder is made; Ryuzi has no auto memory (ADR 0055) | f07-context-and-memory/30 |
| R44 | unmeasured | gap: nothing records memory consolidation; Ryuzi has none | f07-context-and-memory/31 |
| R46 | unmeasured | gap: nothing records `/init`; Ryuzi lists it, and its run does nothing | f07-context-and-memory/28 |
| R48 | partial | `crates/ryuzi-engine/src/application/tools.rs::choice_two_for_a_path_outside_grants_its_folder; crates/ryuzi-engine/src/application/tools.rs::granting_the_primary_folder_announces_it_once` gap: the cache marker on the update and its plain-string form in later requests (`fixtures/authorization/grant-update-request-120x40.json`) are compared by no test of the request on the wire | f07-context-and-memory/14 |
| R49 | unmeasured | gap: added by the final review of 2026-12-18; nothing records the reference's behaviour yet, and Ryuzi has no proof of it | f07-context-and-memory/12 |
| R50 | unmeasured | gap: added by the final review of 2026-12-18; nothing records the reference's behaviour yet, and Ryuzi has no proof of it | f07-context-and-memory/13 |
| R51 | unmeasured | gap: added by the final review of 2026-12-18; nothing records the reference's behaviour yet, and Ryuzi has no proof of it | f07-context-and-memory/08 |
