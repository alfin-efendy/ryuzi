# Ledger: F01 CLI and print

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

The ticket cells stay `—` until ticket 25 of the docs-restructure-parity-audit plan cuts this family's tickets and names the work ticket of each open row.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | delivered | `tests/cli_root.rs::root_help_in_a_fresh_pipe; tests/cli_root.rs::short_aliases_in_a_fresh_pipe` | — |
| R2 | delivered | `tests/terminal_help.rs::help_on_an_80x24_pseudo_console; tests/terminal_help.rs::help_on_a_120x40_pseudo_console; tests/terminal_help.rs::help_on_a_40x20_pseudo_console; tests/terminal_help.rs::help_leaves_the_console_modes_unchanged_on_an_80x24_pseudo_console` | — |
| R3 | unmeasured | gap: nothing records whether the root offers `help [command]`, and Ryuzi has no `help` subcommand | — |
| R4 | partial | `tests/cli_version.rs::root_version_in_a_fresh_pipe; tests/cli_root.rs::short_capital_version_in_a_fresh_pipe; tests/cli_root.rs::version_then_help_in_a_fresh_pipe; tests/cli_root.rs::help_then_version_in_a_fresh_pipe; tests/cli_root.rs::version_extra_operand_in_a_fresh_pipe` gap: the operand positions and the short version and help forms are pinned non-successful by `tests/cli_root.rs`, not compared with `fixtures/cli/version-operand-positions.json` and `fixtures/cli/short-version-help-precedence.json` | — |
| R5 | partial | `tests/cli_root.rs::version_verbose_in_a_fresh_pipe; tests/cli_root.rs::version_verbose_forms_in_a_fresh_pipe; tests/cli_root.rs::version_verbose_without_git_metadata` gap: the build script can keep a stale commit (a build where git cannot run, a packed ref moved from another worktree, the reftable backend, disabled reflogs, the first commit on an unborn HEAD) | — |
| R6 | delivered | `tests/cli_root.rs::unknown_option_in_a_fresh_pipe; tests/cli_root.rs::near_miss_options_in_a_fresh_pipe; tests/cli_root.rs::near_miss_two_long_names_in_a_fresh_pipe; tests/cli_root.rs::unknown_option_shapes_in_a_fresh_pipe` | — |
| R7 | delivered | `tests/cli_root.rs::missing_model_value_in_a_fresh_pipe; tests/cli_root.rs::missing_output_format_value_in_a_fresh_pipe; tests/print.rs::print_invalid_formats_are_rejected_while_parsing` | — |
| R8 | partial | `tests/cli_root.rs::uncleared_boundaries_stay_non_successful_in_a_fresh_pipe` gap: `--verbose=1`, `-vx` and `mcp --verison` are pinned non-successful only; `fixtures/cli/combined-short-and-verbose-forms.json`, `fixtures/cli/combined-continue-prompt.json`, `fixtures/cli/parser-short-and-unknown.json` and `fixtures/cli/attached-value-and-subcommand-option-shapes.json` are compared by no test | — |
| R9 | partial | `tests/cli_root.rs::hidden_options_in_a_fresh_pipe; tests/cli_root.rs::hidden_option_checks_match_their_fixtures_in_a_fresh_pipe; tests/cli_root.rs::hosted_uses_are_unavailable_in_a_fresh_pipe` gap: `fixtures/cli/sdk-url-duplicates.json` is compared by no test | — |
| R10 | delivered | `tests/cli_root.rs::help_reader_closes_early_in_a_fresh_pipe; tests/cli_root.rs::version_reader_closed_in_a_fresh_pipe; tests/cli_root.rs::parser_errors_with_stderr_closed_in_a_fresh_pipe; tests/cli_root.rs::root_queries_with_stderr_closed_in_a_fresh_pipe; tests/print.rs::print_errors_with_stderr_closed_as_measured; tests/print.rs::print_no_input_with_stderr_closed` | — |
| R11 | delivered | `tests/cli_root.rs::root_help_in_a_fresh_pipe; tests/cli_root.rs::unknown_option_in_a_fresh_pipe; tests/print.rs::print_no_input_sends_nothing` | — |
| R12 | delivered | `tests/print.rs::print_stdin_text_against_the_mock_provider; tests/print.rs::print_argument_forms_answer_as_measured; tests/print.rs::print_joins_the_argument_and_stdin; tests/print.rs::print_joins_the_argument_and_stdin_keeping_crlf_and_empty_parts` | — |
| R13 | partial | `tests/print.rs::print_no_input_sends_nothing; tests/print.rs::print_whitespace_only_input_sends_nothing; tests/print.rs::print_input_and_value_errors_as_measured; tests/print.rs::print_reports_a_missing_model_after_the_input_checks_and_before_the_provider_settings` gap: `fixtures/print/unicode-whitespace.json` and `fixtures/print/input-checks-before-provider-settings.json` are compared by no test | — |
| R14 | partial | `tests/print.rs::print_input_limit_cases_reach_the_provider_unchanged` gap: the refusal of stdin beyond the limit that `fixtures/print/large-stdin.json` records is compared by no test | — |
| R15 | measured | `fixtures/print/non-utf8-input.json` gap: no test compares Ryuzi with the fixture | — |
| R16 | measured | `fixtures/print/unreadable-or-terminal-stdin.json; fixtures/cli/prompt-argument-with-held-stdin.json; fixtures/print/argv-refusals-with-held-stdin.json` gap: no test compares Ryuzi with these fixtures, and Ryuzi writes no warning for a stdin pipe held open | — |
| R17 | partial | `tests/print.rs::print_temporary_root_follows_ryuzi_tmpdir_then_temp_then_tmp; tests/print.rs::print_temporary_root_without_temp_or_tmp_is_temp_in_systemroot_then_windir` gap: the second test fails under load when it finds a Session's lock file beside its journal in the temporary root | — |
| R18 | delivered | `tests/print.rs::print_stdin_text_against_the_mock_provider; tests/print.rs::print_invalid_formats_are_rejected_while_parsing` | — |
| R19 | delivered | `tests/print.rs::print_json_result_against_the_mock_provider; tests/stream_json.rs::json_output_escapes_what_the_comparator_escapes; tests/stream_json.rs::json_result_usage_keeps_the_members_beyond_the_four_counts` | — |
| R20 | delivered | `tests/stream_json.rs::stream_json_writes_init_one_assistant_record_per_block_and_the_result; tests/stream_json.rs::stream_json_writes_each_record_once_its_event_arrives; tests/stream_json.rs::stream_json_print_requirements` | — |
| R21 | partial | `tests/print.rs::print_max_turns_ends_stream_json_with_one_error_result; tests/stream_json.rs::stream_json_result_usage_keeps_the_members_beyond_the_four_counts` gap: `fixtures/print/failures-json-and-stream-json.json` and `fixtures/print/no-key-json-and-stream-json.json` are compared by no test | — |
| R22 | unmeasured | gap: no fixture records `--json-schema`; Ryuzi shows the option in help only and writes no structured output | — |
| R23 | partial | `tests/stream_json.rs::stream_json_input_runs_two_user_records_one_after_the_other; tests/stream_json.rs::stream_json_input_joins_the_records_queued_behind_the_first; tests/stream_json.rs::stream_json_input_with_a_malformed_line_sends_nothing; tests/stream_json.rs::a_malformed_line_names_the_type_the_comparators_pattern_finds` gap: `fixtures/print/stream-json-input-batching.json` is compared by no test | — |
| R24 | measured | `fixtures/print/stream-json-partial-messages.json; fixtures/print/stream-json-partial-interrupt.json; fixtures/print/stream-json-partial-thinking-and-tool.json` gap: Ryuzi refuses `--include-partial-messages` and writes no `stream_event` record | — |
| R25 | unmeasured | gap: the stream-json fixtures list `--replay-user-messages` as not covered; Ryuzi shows the option in help only | — |
| R26 | partial | `tests/print/hooks.rs::print_hook_marker_with_and_without_option` gap: Ryuzi writes no `system/stop_hook_summary` record | — |
| R27 | unmeasured | gap: no fixture records `--forward-subagent-text`; Ryuzi shows the option in help only | — |
| R28 | delivered | `tests/stream_json.rs::system_init_keeps_every_key_with_ryuzis_values` | — |
| R29 | partial | `tests/stream_json.rs::openai_stream_json_output_reports_a_retry_and_the_assistant_request_id` gap: Ryuzi writes no `system/api_error` record | — |
| R30 | delivered | `tests/stream_json.rs::stream_json_writes_thinking_tokens_as_each_thinking_delta_arrives; tests/stream_json.rs::stream_json_reports_a_thinking_block_and_its_token_estimate` | — |
| R31 | partial | `tests/print/stop.rs::a_system_message_is_shown` gap: Ryuzi writes no `system/status` or `system/notification` record | — |
| R32 | partial | `tests/tool_loop.rs::a_failed_notification_turn_tells_the_ends_taken_up_before_its_result; tests/tool_loop.rs::a_sub_agents_background_command_has_no_task_records` gap: Ryuzi writes no `task_progress`, `task_summary`, `agents_killed` or `subagent_file_changes` record | — |
| R33 | partial | `tests/print/pre_tool.rs::mcp_hook_ask_matches_bash` gap: Ryuzi writes no `permission_retry`, `permission_check_status`, `late_allow_not_run` or `inherited_asks_settled` record | — |
| R34 | unmeasured | gap: no fixture records these records, and Ryuzi writes none of them | — |
| R35 | unmeasured | gap: no stream-json fixture records these records; Ryuzi writes `compact_boundary` to the Session journal only, not to stream-json | — |
| R36 | unmeasured | gap: no stream-json fixture records these records; Ryuzi writes `turn_duration` to the Session journal only, not to stream-json | — |
| R37 | unmeasured | gap: no stream-json fixture records these records; Ryuzi writes `local_command` to the Session journal only, not to stream-json | — |
| R38 | unmeasured | gap: no fixture records these records, and Ryuzi writes none of them | — |
| R40 | measured | `fixtures/extensions/pretooluse-hook-bounds-and-json-print.json` gap: Ryuzi writes a `tool_progress` record for a hook's heartbeat only, and no test compares it with the fixture | — |
| R41 | unmeasured | gap: no fixture records a `rate_limit_event` record, and Ryuzi writes none | — |
| R43 | unmeasured | gap: no fixture records these records, and Ryuzi writes none | — |
| R44 | unmeasured | gap: no fixture records these records, and Ryuzi writes none | — |
| R45 | measured | `fixtures/cli/parser-short-and-unknown.json` gap: the fixture records the parse of `-d <filter>` only; Ryuzi accepts the debug options and writes no debug log | — |
| R46 | measured | `fixtures/print/debug-to-stderr.json; fixtures/print/debug-to-stderr-argument.json` gap: Ryuzi writes no debug lines on stderr | — |
| R47 | unmeasured | gap: no fixture records what `/debug` does (the discovery fixtures list it only as a bundled skill row with its description elided), and Ryuzi neither lists nor runs it | — |
| R48 | delivered | `tests/print.rs::print_finishes_the_turn_when_stdout_is_closed` | — |
