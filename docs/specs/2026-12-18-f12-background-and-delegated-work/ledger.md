# Ledger: F12 background and delegated work

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

The ticket cell of a `partial`, `measured` or `unmeasured` row names the work ticket of [tickets/](tickets/) that covers it. A `delivered` row keeps `—`: ticket 36, "Delivered before this plan", records it.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | partial | `apps/cli/tests/tool_loop/agent.rs::offer; apps/cli/tests/tool_loop/agent.rs::restricted_offer_omits_listing; apps/cli/tests/tool_loop/agent.rs::search_needs_deferred_tools; tests/fixtures/background/subagent-offer-print.json` gap: the shell offers no Agent tool; Ryuzi offers 4 of the 7 properties `tests/fixtures/background/subagent-offer-print.json` records (`model`, `effort` and `isolation` are missing) and its own description, of which the test compares only the property types; `name`, `team_name`, `mode` and `cwd` of the reference schema have no recording | f12-background-and-delegated-work/01 |
| R2 | delivered | `apps/cli/tests/tool_loop/agent.rs::run_2; apps/cli/tests/tool_loop/agent.rs::read; apps/cli/tests/tool_loop/agent.rs::bound; apps/cli/tests/tool_loop/agent.rs::two_calls; apps/cli/tests/tool_loop/agent.rs::retries_exhausted; apps/cli/tests/tool_loop/agent.rs::private_context; apps/cli/tests/tool_loop/agent.rs::stream_hides_child_rounds` | — |
| R3 | measured | `tests/fixtures/background/subagent-run-print.json` gap: Ryuzi refuses `run_in_background` (`apps/cli/tests/tool_loop/agent.rs::background`) and runs every sub-agent in the foreground | f12-background-and-delegated-work/02 |
| R4 | measured | `tests/fixtures/background/subagent-background-120x40.json; tests/fixtures/background/subagent-run-120x40.json` gap: the shell has no Agent tool and no background agent rows | f12-background-and-delegated-work/07 |
| R5 | measured | `tests/fixtures/background/subagents-parallel-120x40.json` gap: no grouped launch row and no parallel background agents | f12-background-and-delegated-work/07 |
| R6 | measured | `tests/fixtures/background/nested-agents-120x40.json` gap: Ryuzi offers no Agent tool inside a sub-agent and has no spawn depth limit | f12-background-and-delegated-work/02 |
| R7 | measured | `tests/fixtures/background/subagent-escape-120x40.json` gap: no background agents to stop in the shell | f12-background-and-delegated-work/07 |
| R8 | measured | `tests/fixtures/background/subagent-navigation-120x40.json` gap: no agent views in the shell | f12-background-and-delegated-work/08 |
| R9 | measured | `tests/fixtures/background/subagent-detailed-transcript-120x40.json` gap: no background Agent call to expand in the shell | f12-background-and-delegated-work/08 |
| R10 | partial | `apps/cli/tests/tool_loop/agent.rs::offer; apps/cli/tests/tool_loop/agent.rs::unknown_type; apps/cli/tests/tool_loop/agent.rs::unknown_type_lists_the_types` gap: only `general-purpose` is built in; `Explore`, `Plan`, `statusline-setup`, `claude-code-guide` and `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS` and `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` are missing | f12-background-and-delegated-work/03 |
| R11 | unmeasured | gap: no recording of a fork sub-agent, and Ryuzi has no fork type | f12-background-and-delegated-work/03 |
| R12 | unmeasured | gap: no recording of the sub-agent Model and effort order; Ryuzi reads none of the sub-agent variables | f12-background-and-delegated-work/04 |
| R13 | delivered | `apps/cli/tests/tool_loop/agent.rs::file_agents_are_listed_with_their_tools; apps/cli/tests/tool_loop/agent.rs::custom_type; apps/cli/tests/tool_loop/agent.rs::declared_tools_are_offered_in_declared_order; apps/cli/tests/tool_loop/agent.rs::undeclared_tool; apps/cli/tests/tool_loop/agent.rs::file_exclusions; apps/cli/tests/tool_loop/agent.rs::project_agent_hides_the_users; apps/cli/tests/tool_loop/agent.rs::type_name_ignores_case_and_separators; apps/cli/tests/tool_loop/agent.rs::ambiguous_type; tests/fixtures/background/subagent-custom-print.json` | — |
| R14 | unmeasured | gap: no recording of `--agents`, and Ryuzi has no such option | f12-background-and-delegated-work/05 |
| R15 | unmeasured | gap: no recording of `--agent` or the `agent` setting, and Ryuzi has neither | f12-background-and-delegated-work/05 |
| R16 | partial | `apps/cli/tests/tool_loop/agent.rs::bash_denied; apps/cli/tests/tool_loop/agent.rs::bash_allowed; apps/cli/tests/tool_loop/agent.rs::deny_agent; apps/cli/tests/tool_loop/agent.rs::parent_ask; apps/cli/tests/tool_loop/agent.rs::parent_server; apps/cli/tests/tool_loop/agent.rs::ignored_agent_settings; tests/fixtures/background/subagent-bash-120x40.json` gap: the interactive permission prompt of a sub-agent is not built (`tests/fixtures/background/subagent-bash-120x40.json`) | f12-background-and-delegated-work/08 |
| R17 | unmeasured | gap: no recording of SubagentHandback, and Ryuzi has no such tool | f12-background-and-delegated-work/06 |
| R18 | measured | `tests/fixtures/background/list-agents-and-send-message-120x40.json` gap: ListAgents and `/list-agents` are not built | f12-background-and-delegated-work/09 |
| R19 | measured | `tests/fixtures/background/list-agents-and-send-message-120x40.json` gap: SendMessage is not built | f12-background-and-delegated-work/09 |
| R20 | unmeasured | gap: no recording of messages between Sessions; cross-session SendMessage, `notify_when_idle` and `crossSessionInbound` are not built | f12-background-and-delegated-work/10 |
| R22 | unmeasured | gap: no recording of progress summaries | f12-background-and-delegated-work/06 |
| R23 | unmeasured | gap: no recording of the concurrency limit or the stall timeout | f12-background-and-delegated-work/02 |
| R24 | unmeasured | gap: no recording of the configuration warning or the sub-agent history variables | f12-background-and-delegated-work/04 |
| R25 | unmeasured | gap: no recording of `/subtask`, and Ryuzi lists the name only | f12-background-and-delegated-work/11 |
| R26 | measured | `tests/fixtures/background/agents-command-with-project-agent-120x40.json` gap: Ryuzi lists `/agents` and does not print the removal notice | f12-background-and-delegated-work/11 |
| R27 | delivered | `apps/cli/tests/tool_loop.rs::bg_start_print; apps/cli/tests/tool_loop.rs::print_a_background_commands_end_during_its_turn_is_sent_within_it; apps/cli/tests/tool_loop.rs::a_background_command_with_a_key_is_masked_in_the_journal; apps/cli/tests/tool_loop.rs::a_sub_agents_background_command_has_no_task_records; apps/cli/tests/tool_loop.rs::a_failed_notification_turn_tells_the_ends_taken_up_before_its_result; apps/cli/tests/tool_loop.rs::an_interrupted_notification_turn_tells_the_ends_taken_up_before_its_result; apps/cli/tests/terminal_shell.rs::a_background_commands_end_starts_a_turn_with_allowed_tools_given_at_launch; apps/cli/tests/sessions.rs::print_reopens_a_session_whose_bash_call_started_a_background_command; apps/cli/tests/print/stop.rs::a_notification_turn_runs_no_stop_hook` | — |
| R28 | partial | `apps/cli/tests/tool_loop.rs::background_task_read_print; tests/fixtures/background/background-task-read-print.json` gap: only case `bs-read-running` is compared; `bs-read-ended`, the Read after the command ended, is left out because Ryuzi runs no PostToolUse hook for a background start | f12-background-and-delegated-work/13 |
| R29 | delivered | `apps/cli/tests/tool_loop.rs::bk_stop_print; apps/cli/tests/tool_loop.rs::bk_stop_shellid_print; apps/cli/tests/tool_loop.rs::bk_stop_ended_print; apps/cli/tests/tool_loop.rs::bg_unknown_stop_print; apps/cli/tests/tool_loop.rs::background_task_stop_print` | — |
| R30 | measured | `tests/fixtures/background/bg-monitor-print.json; tests/fixtures/background/bg-monitor-tty-120x40.json` gap: Monitor is not built; the Provider adapter only maps its name | f12-background-and-delegated-work/12 |
| R31 | delivered | `apps/cli/src/adapters/input/tui/tests/background_footer.rs::one_idle; apps/cli/src/adapters/input/tui/tests/background_footer.rs::two_idle; apps/cli/src/adapters/input/tui/tests/background_footer.rs::open_list; apps/cli/src/adapters/input/tui/tests/background_footer.rs::detail_enter_and_space; apps/cli/src/adapters/input/tui/tests/background_footer.rs::list_x; apps/cli/src/adapters/input/tui/tests/background_footer.rs::stop_task; apps/cli/src/adapters/input/tui/tests/background_footer.rs::no_shell; apps/cli/src/adapters/input/tui/tests/background_footer/exit.rs::exit_dialog; apps/cli/src/adapters/input/tui/tests/background_footer/exit.rs::exit_and_stop_tasks; apps/cli/tests/terminal_shell.rs::ctrl_b_moves_the_running_bash_process_and_exit_stops_it` | — |
| R32 | partial | `apps/cli/src/adapters/input/tui/tests/background_footer.rs::open_list; tests/fixtures/background/subagent-tasks-120x40.json` gap: `/tasks` and its sub-agent rows are not built (`tests/fixtures/background/subagent-tasks-120x40.json`) | f12-background-and-delegated-work/11 |
| R33 | partial | `apps/cli/tests/tool_loop.rs::print_a_background_commands_end_during_its_turn_is_sent_within_it; apps/cli/tests/tool_loop.rs::print_ctrl_c_while_waiting_for_a_background_command_ends_the_wait; apps/cli/tests/tool_loop.rs::print_ctrl_break_while_waiting_for_a_background_command_leaves_no_task_folder; apps/cli/tests/print/stop.rs::an_ended_background_command_is_no_longer_listed` gap: `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` is not read, and no recording gives the ceiling | f12-background-and-delegated-work/13 |
| R34 | unmeasured | gap: no recording of the background task switches, and Ryuzi reads none of them | f12-background-and-delegated-work/13 |
| R35 | unmeasured | gap: no recording of Yield or Poll, and Ryuzi has neither | f12-background-and-delegated-work/14 |
| R36 | unmeasured | gap: no recording of background MCP tasks, and Ryuzi has none | f12-background-and-delegated-work/15 |
| R37 | delivered | `apps/cli/tests/tool_loop/tasks.rs::task_offers_in_print; apps/cli/tests/tool_loop/tasks.rs::task_tools_default_only_to_measured_models; apps/cli/tests/tool_loop/tasks.rs::task_changes_and_journal_replay_in_print; apps/cli/tests/tool_loop/tasks.rs::reopened_session_reads_back_its_task_list; apps/cli/tests/tool_loop/tasks.rs::reopened_session_skips_task_files_it_cannot_read; apps/cli/tests/tool_loop/tasks.rs::task_input_validation` | — |
| R39 | measured | `tests/fixtures/background/bg-launch-piped.json; tests/fixtures/background/bg-start-1-print.json` gap: Ryuzi has no background Sessions; the parser knows the words only | f12-background-and-delegated-work/16 |
| R40 | measured | `tests/fixtures/background/bg-launch-piped.json` gap: no background service | f12-background-and-delegated-work/16 |
| R41 | measured | `tests/fixtures/background/agents-list-piped.json` gap: `agents` and its options are not built | f12-background-and-delegated-work/17 |
| R42 | unmeasured | gap: no recording of the agent view or its dispatch options | f12-background-and-delegated-work/19 |
| R43 | measured | `tests/fixtures/background/logs-piped.json` gap: `logs` is not built | f12-background-and-delegated-work/17 |
| R44 | measured | `tests/fixtures/background/attach-120x40.json` gap: `attach` is not built | f12-background-and-delegated-work/18 |
| R45 | measured | `tests/fixtures/background/stop-and-kill.json` gap: `stop` and `kill` are not built | f12-background-and-delegated-work/17 |
| R46 | measured | `tests/fixtures/background/rm-piped.json; tests/fixtures/background/bg-worktree-permission.json` gap: `rm` and its options are not built | f12-background-and-delegated-work/23 |
| R47 | measured | `tests/fixtures/background/bg-resume.json` gap: `--bg --resume` is not built | f12-background-and-delegated-work/18 |
| R48 | unmeasured | gap: no recording of `respawn` | f12-background-and-delegated-work/19 |
| R49 | unmeasured | gap: no recording of `/background`; Ryuzi lists the name only | f12-background-and-delegated-work/20 |
| R50 | unmeasured | gap: no recording of `/stop` in a background Session | f12-background-and-delegated-work/20 |
| R51 | unmeasured | gap: no recording of `/daemon` | f12-background-and-delegated-work/20 |
| R52 | measured | `tests/fixtures/background/bg-launch-piped.json` gap: Ryuzi reads neither `disableAgentView` nor `RYUZI_DISABLE_AGENT_VIEW` | f12-background-and-delegated-work/21 |
| R53 | unmeasured | gap: no recording of a background Session in tmux | f12-background-and-delegated-work/24 |
| R54 | unmeasured | gap: no recording of `worktree.bgIsolation` | f12-background-and-delegated-work/23 |
| R55 | measured | `tests/fixtures/background/bg-launch-piped.json` gap: Ryuzi makes no title, classification or label request for a background Session | f12-background-and-delegated-work/21 |
| R56 | measured | `tests/fixtures/background/bg-worktree-permission.json` gap: `--worktree` is not built | f12-background-and-delegated-work/22 |
| R57 | unmeasured | gap: no recording of `--tmux` | f12-background-and-delegated-work/24 |
| R58 | unmeasured | gap: no recording of EnterWorktree or ExitWorktree, and Ryuzi has neither | f12-background-and-delegated-work/25 |
| R59 | unmeasured | gap: no recording of the `worktree` settings | f12-background-and-delegated-work/22 |
| R61 | unmeasured | gap: no recording of a sub-agent in a worktree | f12-background-and-delegated-work/26 |
| R62 | unmeasured | gap: no recording of agent teams | f12-background-and-delegated-work/27 |
| R63 | unmeasured | gap: no recording of a teammate process | f12-background-and-delegated-work/27 |
| R64 | unmeasured | gap: no recording of observer agents | f12-background-and-delegated-work/28 |
| R65 | unmeasured | gap: no recording of coordinator mode | f12-background-and-delegated-work/29 |
| R66 | unmeasured | gap: no recording of the Workflow tool, and Ryuzi has none | f12-background-and-delegated-work/30 |
| R67 | unmeasured | gap: no recording of the workflow switches | f12-background-and-delegated-work/31 |
| R68 | unmeasured | gap: no recording of the size guideline or warning | f12-background-and-delegated-work/31 |
| R70 | unmeasured | gap: no recording of the `ultracode` keyword or setting | f12-background-and-delegated-work/31 |
| R71 | unmeasured | gap: no recording of `/workflows`; Ryuzi lists the name only | f12-background-and-delegated-work/32 |
| R73 | unmeasured | gap: no recording of the Cron tools, and Ryuzi has none | f12-background-and-delegated-work/33 |
| R74 | unmeasured | gap: no recording of ScheduleWakeup or the dynamic `/loop` | f12-background-and-delegated-work/34 |
| R75 | unmeasured | gap: no recording of proactivity | f12-background-and-delegated-work/35 |
| R78 | unmeasured | gap: added by the final review of 2026-12-18; nothing records the reference's behaviour yet, and Ryuzi has no proof of it | f12-background-and-delegated-work/26 |
