# windows-failures: which tests fail on Windows, and why?

Read from [the first run of the Windows suite](https://github.com/alfin-efendy/ryuzi/actions/runs/53087294035) on 2027-01-01, on `main` at b3addff50. All but one were repaired on the same day, and that one has not failed again. The next section says how. The sections after it describe the first run as it was read then.

## What became of them

| Run | Commit | Passed | Failed |
|---|---|---|---|
| [First run](https://github.com/alfin-efendy/ryuzi/actions/runs/53087294035) | b3addff50, `main` | 8,957 | 289 |
| [After pull request 247](https://github.com/alfin-efendy/ryuzi/actions/runs/53107776262) | 29c377b20 | 9,234 | 14 |
| [After the repairs of pull request 253](https://github.com/alfin-efendy/ryuzi/actions/runs/53131553040) | dc3e5ec27 | 9,249 | 0 |
| [The same code on `main`](https://github.com/alfin-efendy/ryuzi/actions/runs/53136716855) | ff4b412e8 | 9,249 | 0 |
| [A later commit of `main`](https://github.com/alfin-efendy/ryuzi/actions/runs/53157896632) | 5e3261c0d | 9,249 | 0 |

**The 275.** Pull request 247 makes the user the owner of Ryuzi's own files, also when Ryuzi runs as an administrator. 274 of the tests passed after it, which confirms the reason. The last one, `a_sub_agent_cannot_write_the_main_checkout_of_an_unisolated_session`, had a fault of its own.

**The last 14.** They were that test and 13 of "The other 14" below. All causes lie in tests or test tools, and pull request 253 repairs them:

- **The seven tests of `conpty-capture`.** Their PowerShell child gets an almost empty environment. Its first cmdlet, `Start-Sleep`, took 17 to 30 seconds there, and `[Threading.Thread]::Sleep` took 6 ms.
- **`a_cut_after_the_status_line_is_retried_and_then_sent_once_without_streaming`.** On Windows a reset discards what the client has not read yet. The mock could lose the status line that way, and Ryuzi then took the attempt for a connection that closed before the reply.
- **`a_sub_agent_cannot_write_the_main_checkout_of_an_unisolated_session`.** The end of a sub-agent starts one more Turn. The test could list the Session during that Turn and find it busy.
- **`version_verbose_without_git_metadata`.** The test gave CMake a toolchain path with `..` in it. CMake 4.5 takes such a path in the environment variable for another toolchain and stops without a reason. The length of the path, suspected below, played no part.
- **`print_bash_shapes`, `print_bash_unrelated_rules`, `print_bash_ended_by_a_signal_returns_the_measured_results` and `a_refused_sign_in_ends_the_clone`.** The runner's Git, Bash and curl are newer than the recorded ones and word a line differently.

`connections_closed_or_reset_before_the_status_line_are_retried` has passed in every run since the first. Nothing was changed for it, so it can fail by 10 ms again.

## Answer
- 289 tests failed, 8,957 passed and 1,450 were ignored. The job took 89 minutes of its 120.
- 275 of them fail for what looks like one reason: Ryuzi refuses its own files when it runs as an administrator.
- The other 14 have small reasons of their own. Seven of them are tests of the tool `conpty-capture`.

## The 275: Ryuzi as an administrator
- `check_owner` in `crates/ryuzi-engine/src/adapters/output/daemon/private.rs` demands that a file of the service belongs to the user of the process.
- Windows gives the files of an elevated process to the group Administrators by default. The jobs of GitHub's Windows runners run elevated.
- So Ryuzi refuses a lock or a key that it has just made, with "the file belongs to another user". The inbox of a Session then does not open. The background service ends with "Couldn't start the background service: it exited with status 1 before it answered."
- 156 of the tests name one of these messages. For the other 119 the reason is read from the code: they need the inbox or the service.
- No run without administrator rights has confirmed this yet.
- A person who starts Ryuzi from an elevated terminal probably meets the same refusal.
- The owner chose on 2027-01-01 that Ryuzi makes the user the owner of these files, so that the check stays strict. The repair is a change of its own.

## The other 14

| Test | First line of the failure | What is known |
|---|---|---|
| `print_bash_shapes`, `print_bash_unrelated_rules` (`apps/cli/tests/tool_loop.rs`, line 1991) | `left: "git version 2.56.1.windows.2"`, `right: "git version 2.50.1.windows.1"` | The tests want the Git version of the machine that made the recording. |
| `print_bash_ended_by_a_signal_returns_the_measured_results` (`apps/cli/tests/tool_loop.rs`, line 8257) | `left: "Exit code 143\nsp-before\nTerminated                 bash -c 'kill -TERM $$'"`, `right: "Exit code 143\nsp-before\nTerminated"` | This Bash names the command that ended. |
| `a_refused_sign_in_ends_the_clone` (`apps/cli/tests/plugin_marketplaces/replay.rs`, line 194) | `Failed to connect to 127.0.0.1:9` where the test wants `Failed to connect to 127.0.0.1 port 9` | The Git of the runner, or its curl, words the message differently. |
| `connections_closed_or_reset_before_the_status_line_are_retried` (`apps/cli/tests/stream_json.rs`, line 4267) | `close-twice-then-reply-sj: wait 1 took 490 ms, outside 500-625 ms` | 10 ms too early. |
| `a_cut_after_the_status_line_is_retried_and_then_sent_once_without_streaming` (`apps/cli/tests/stream_json.rs`, line 4904) | `reset-after-status-line-on-every-attempt-sj`, `left: 11`, `right: 12` | One request less than expected. The reason is not known. |
| `version_verbose_without_git_metadata` (`apps/cli/tests/cli_root.rs`, line 173) | `building the copy failed: exit code: 101` | CMake could not make its test project for `btls-sys`. The path of the copy is long, which may be the reason. |
| `a_settle_waits_for_a_program_that_has_yet_to_read_a_resize` (`tools/conpty-capture/src/main.rs`, line 1565) | `left: "ready"`, `right: "ready resized"` | See below. |
| `a_wait_does_not_press_again_before_the_last_press_is_read` (`tools/conpty-capture/src/main.rs`, line 1620) | `left: "ready go"`, `right: "ready go taken 1"` | See below. |
| `a_settle_waits_for_the_rest_of_a_text` (`tools/conpty-capture/src/main.rs`, line 1543) | `left: "ready b"`, `right: "ready b cd"` | See below. |
| `unanswered_ms_waits_for_the_answer_to_a_steps_input` (`tools/conpty-capture/src/main.rs`, line 1486) | `left: "ready"`, `right: "ready late"` | See below. |
| `wait_for_background_waits_until_the_cell_has_the_colour` (`tools/conpty-capture/src/main.rs`, line 1386) | `left: [true, true, false, null]`, `right: [true, true, true, false]` | See below. |
| `wait_for_not_inverse_waits_until_the_cell_is_drawn_plain` (`tools/conpty-capture/src/main.rs`, line 1359) | The wait for a plain cell ended without a match after 20 seconds. | See below. |
| `wait_for_title_change_waits_for_a_title_written_after_it_starts` (`tools/conpty-capture/src/main.rs`, line 1409) | The wait for a new title ended without a match after 20 seconds. | See below. |

The seven tests of `conpty-capture` start a PowerShell program that waits with `Start-Sleep` and then prints more. That later text, colour or title did not come in time. The reason is not known.

## Tests that were watched
- `an_agent_that_comes_during_a_long_look_has_its_worktree_at_once`, repaired in pull request 241, passed.
- All tests of `tui::terminal::mode::tests` passed. Under Wine, four of them had failed.
- `a_refused_connection_is_retried_ten_times` passed. It holds a port in use and expects a refusal, as pull request 244 does.

## Every test of the 275

### `apps/cli/src/adapters/input/tui/conversation/peers/tests.rs`: 15

Line 35: `called 'Option::unwrap()' on a 'None' value`

- `a_held_message_goes_before_one_that_comes_with_its_release`
- `a_held_message_is_reviewed_once_only_the_classes_hold_it`
- `a_held_message_of_several_lines_is_previewed_and_reviewed_line_by_line`
- `a_held_message_that_gives_way_to_a_newer_one_has_expired`
- `a_message_the_guard_drops_is_told_to_its_sender_alone`
- `a_new_conversation_is_not_told_of_the_last_ones_notices`
- `a_release_names_what_changed`
- `a_review_fits_a_low_screen`
- `a_sender_is_told_what_became_of_its_message`
- `an_approval_does_not_override_a_setting_changed_meanwhile`
- `an_approved_message_without_room_is_dropped_and_says_so`
- `held_messages_over_the_rate_follow_when_there_is_room`
- `the_end_of_a_held_message_is_told_whatever_else_was_dropped`
- `waiting_messages_are_bounded`
- `what_became_of_a_sent_message_draws_a_row_and_is_kept_for_the_model`

### `apps/cli/src/adapters/input/tui/tests/leaving.rs`: 1

Line 537: `assertion 'left == right' failed / left: None / right: Some(Carried { rules: [], dropped: [], folders: [], tasks: [], words: None, ended: [Notices { texts: […`

- `leaving::a_notice_of_ended_work_is_kept_until_the_conversation_holds_it`

### `apps/cli/src/adapters/input/tui/tests/peer_messages.rs`: 3

Line 58: `called 'Option::unwrap()' on a 'None' value`

- `peer_messages::an_enter_in_one_go_with_an_early_one_answers_no_review`
- `peer_messages::the_interrupt_hint_leaves_the_answers_of_a_review_on_the_screen`

Line 114: `called 'Option::unwrap()' on a 'None' value`

- `peer_messages::a_peers_turn_settles_a_waiting_row_with_no_run_left`

### `apps/cli/tests/background.rs`: 78

Line 383: `the shell's registration within 60s`

- `an_explicit_inbox_path_is_bound_and_a_busy_or_invalid_one_refused`

Line 383: `the held start within 40s`

- `resume::a_launch_does_not_wait_for_a_conversation_that_starts`

Line 383: `an idle Session within 60s`

- `resume::a_job_that_cannot_take_its_conversation_again_is_left_as_it_is`
- `resume::a_running_conversation_gets_no_second_worker`
- `resume::a_stopped_conversation_goes_on_from_a_folder_that_is_not_trusted`
- `resume::a_stopped_conversation_goes_on_in_its_job`

Line 383: `a background Session within 60s`

- `slash::a_first_prompt_its_hook_looks_at_is_left_behind_at_exit`
- `slash::a_reply_that_ended_before_the_shell_was_left_is_not_told_of_as_lost`
- `slash::left_during_a_reply_goes_on_from_the_words_that_had_come`
- `slash::left_takes_a_long_task_list_along`
- `slash::left_takes_a_waiting_prompt_to_the_background`
- `slash::left_takes_the_task_list_to_the_background`
- `slash::left_while_a_call_runs_takes_its_result_to_the_view`
- `slash::the_exit_question_moves_the_session_to_the_background`

Line 383: `an idle background Session within 60s`

- `slash::a_session_of_one_shell_command_can_be_moved`

Line 383: `the background request within 60s`

- `slash::left_while_a_turn_runs_asks_again_in_the_background`

Line 459: `no short id in ""`

- `agents_json_all_keeps_the_order_across_two_workspaces`
- `agents_json_cwd_lists_the_sessions_of_a_folder_and_below_it`
- `agents_json_lists_each_session_from_its_turn_to_its_stop`
- `an_exiting_service_refuses_dispatch_and_the_next_launch_takes_the_lock`
- `an_unconfirmed_stop_is_not_reported_as_done`
- `attach::a_mode_changed_before_the_first_prompt_is_kept`
- `attach::a_mode_changed_in_the_session_is_the_one_it_wakes_in`
- `attach::a_mode_the_session_did_not_write_itself_is_not_taken`
- `attach::a_replaced_client_cannot_overwrite_its_successors_size_or_draft`
- `attach::a_session_without_a_conversation_is_woken_as_it_was_launched`
- `idle_exit_uses_the_last_settlement_even_after_two_wakes_together`
- `remove::rm_ends_and_removes_stopped_crashed_and_running_jobs`
- `respawn::a_stop_does_not_wait_for_another_session_that_starts`
- `respawn::respawn_ends_a_held_turn_and_sends_nothing_again`
- `respawn::respawn_refuses_a_job_of_another_session`
- `respawn::respawn_says_when_it_cannot_confirm_the_running_process_ended`
- `respawn::respawn_sends_the_prompt_a_stop_kept_back`
- `respawn::respawn_starts_a_session_without_a_conversation_with_its_permission_mode`
- `restart::a_worker_that_ends_at_the_key_question_leaves_the_key_out_of_its_reason`
- `restart::a_worker_that_ends_before_its_session_registers_is_given_up`
- `restart::what_a_restarted_session_says_of_its_job_stands`
- `resume::a_busy_or_partly_named_conversation_is_copied`
- `resume::a_conversation_that_goes_on_is_named_by_its_new_prompt_also_after_a_crash`
- `resume::a_dispatched_session_started_anew_keeps_the_views_options`
- `resume::a_session_stopped_before_its_first_turn_starts_anew_under_its_id`
- `resume::the_conversation_picked_for_a_partial_id_is_copied`
- `slash::stop_keeps_the_sessions_worktree`
- `stop_and_kill_end_the_session_tree_and_keep_its_job_and_journal`
- `stop_does_not_settle_a_different_session_with_the_same_short_id`
- `stop_releases_an_acknowledged_session_before_resume`
- `stop_without_a_durable_record_is_unconfirmed`
- `stop_without_a_worker_does_not_claim_an_unsettled_job`
- `the_roster_keeps_the_workers_arguments_only_in_the_dispatch`
- `the_service_exits_after_the_last_session_settles_and_a_launch_starts_it_again`

Line 910: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `a_second_service_exits_when_the_lock_is_held`

Line 944: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `a_registration_write_failure_does_not_transfer_the_session`

Line 1062: `assertion 'left == right' failed / left: "warning: --bg manages the session id; ignoring --session-id (use --resume <id> to continue an existing session)\nSt…`

- `a_session_id_is_ignored_with_a_warning_and_a_fresh_id`

Line 1089: `assertion 'left == right' failed / left: "Starting background service…\nCouldn't start the background service: it exited with status 1 before it answered.\n"…`

- `a_first_launch_starts_the_service_and_a_warm_launch_reuses_it`

Line 1189: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `a_launch_without_a_prompt_starts_an_idle_session`

Line 1219: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `quoted_prompt_text_and_paths_with_spaces_reach_the_session_unchanged`

Line 1256: `assertion 'left == right' failed: "two words \"quoted\" and a trailing backslash\\": Starting background service… / Couldn't start the background service: it…`

- `awkward_prompts_reach_the_worker_as_one_argument`

Line 1292: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `two_cold_clients_share_one_service`

Line 1352: `assertion 'left == right' failed / left: "Starting background service…\nCouldn't start the background service: it exited with status 1 before it answered.\n"…`

- `ask_starts_a_transient_service`

Line 1378: `assertion 'left == right' failed / left: "Starting background service…\nCouldn't start the background service: it exited with status 1 before it answered.\n"…`

- `a_stale_lock_is_taken_over`

Line 1421: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `the_service_inherits_no_client_file_handle`

Line 1437: `"Starting background service…\nCouldn't start the background service: it exited with status 1 before it answered.\n"`

- `a_worker_that_cannot_start_leaves_the_session_with_the_client`

Line 1480: `assertion failed: started.elapsed() >= Duration::from_secs(6)`

- `a_silent_service_is_not_reported_as_backgrounded`

Line 1570: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `ending_the_console_host_releases_only_its_terminal`
- `ending_the_shell_releases_only_its_terminal`
- `ending_the_worker_releases_only_its_terminal`

Line 1694: `Client exited early: exit code: 1`

- `ending_the_client_before_acknowledgement_withdraws_the_session`
- `ending_the_service_during_dispatch_leaves_no_suspended_session`

Line 1747: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `ending_the_service_after_acknowledgement_releases_the_suspended_session`

Line 2062: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `bash_in_a_hosted_session_has_no_background_job_variable`

Line 2095: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `resize_rejects_malformed_sizes_without_changing_the_console`

Line 2164: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `each_session_runs_in_a_pseudo_console_of_its_own`

Line 2308: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `a_session_runs_its_prompt_after_the_client_exits_and_waits_idle`

Line 2410: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `a_session_without_a_prompt_runs_no_turn`

Line 2459: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `a_background_session_asks_before_bash_runs`

Line 4232: `called 'Option::unwrap()' on a 'None' value`

- `a_session_registers_its_inbox_and_retires_it_at_exit`

Line 4376: `called 'Option::unwrap()' on a 'None' value`

- `only_a_connection_that_authenticates_first_is_heard`

Line 4466: `called 'Option::unwrap()' on a 'None' value`

- `a_peer_is_told_once_when_the_session_is_next_idle_and_at_exit`

### `apps/cli/tests/background/attach.rs`: 39

Line 114: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `attach::a_conversation_the_session_did_not_write_itself_is_refused`
- `attach::a_draft_survives_a_detach_and_a_reattach_without_a_request`
- `attach::a_failed_wake_leaves_the_stopped_job_intact`
- `attach::a_second_client_takes_over_and_the_pending_question_survives`
- `attach::a_session_given_up_without_trust_is_woken_once_its_workspace_is_trusted`
- `attach::a_session_that_cannot_be_restarted_tells_attach_why`
- `attach::a_session_wakes_and_restarts_in_the_conversation_clear_began`
- `attach::a_session_wakes_in_a_resumed_conversation_once_a_turn_ended_there`
- `attach::a_wake_and_a_respawn_at_once_leave_one_process`
- `attach::an_attached_client_draws_colours_only_in_a_terminal_that_takes_them`
- `attach::attach_finds_a_session_by_a_word_of_its_name`
- `attach::attach_follows_a_held_turn_detaches_and_wakes_a_stopped_session`
- `attach::attach_wakes_no_session_whose_conversation_another_process_has_open`
- `attach::attaching_during_a_restart_says_that_the_session_is_starting`
- `attach::console_modes_after_detach`
- `attach::console_modes_after_interrupt`
- `attach::console_modes_after_panic`
- `attach::ctrl_c_exiting_the_shell_gives_the_terminal_back`
- `attach::left_gives_the_terminal_to_the_view_while_the_session_runs_on`
- `attach::losing_the_service_gives_the_terminal_back`
- `attach::the_session_ending_gives_the_terminal_back`
- `attach::wake_refuses_a_different_session_with_the_same_short_id`
- `attach::wake_refuses_a_job_for_another_session`
- `attach::wake_refuses_an_untrusted_workspace`
- `logs::logs_finds_a_session_by_its_id_a_prefix_and_its_name`
- `logs::logs_keeps_a_crashed_sessions_screen_and_says_why_it_cannot_replay_the_others`
- `logs::logs_replay_the_screen_at_the_start_during_the_turn_and_after_it`
- `logs::logs_show_the_last_viewport_of_a_long_reply_and_the_journal_keeps_all_of_it`
- `restart::a_crashed_session_goes_on_in_the_conversation_clear_began`
- `restart::a_crashed_session_is_given_up_when_its_conversation_is_not_its_own_word`
- `slash::a_notice_told_before_a_crash_is_not_told_again`
- `slash::a_restarted_handed_over_session_takes_the_shells_options_again`
- `slash::a_woken_handed_over_session_keeps_what_the_person_set`
- `slash::background_in_an_attached_session_leaves_for_the_agent_view`
- `slash::stop_and_daemon_are_unknown_in_a_shell_while_a_service_runs`
- `slash::stop_in_an_attached_session_stops_it_and_keeps_it`
- `slash::stop_while_a_turn_runs_stops_the_session`
- `slash::the_view_an_attached_client_left_for_takes_it_back`
- `slash::what_is_taken_back_in_the_background_stays_so_after_a_wake`

### `apps/cli/tests/background/disabled.rs`: 1

Line 398: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `disabled::a_session_launched_with_the_view_on_stops_by_its_id`

### `apps/cli/tests/background/fence.rs`: 4

Line 64: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `fence::a_launch_in_any_linked_worktree_is_not_held_to_it`
- `fence::a_restarted_session_is_held_to_the_worktree_its_job_names`
- `fence::a_restarted_session_is_held_to_the_worktree_its_journal_names`
- `fence::an_agent_with_its_own_worktree_leaves_the_shared_checkout_alone`

### `apps/cli/tests/background/isolation.rs`: 10

Line 262: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `isolation::a_launch_in_a_linked_worktree_is_not_guarded`
- `isolation::a_launch_outside_git_is_not_guarded`
- `isolation::a_projects_no_isolation_edits_the_main_checkout_and_rm_deletes_nothing`
- `isolation::a_session_that_leaves_its_worktree_is_guarded_again_and_keeps_it_after_rm`
- `isolation::a_sub_agent_cannot_write_the_main_checkout_of_an_unisolated_session`
- `isolation::no_isolation_edits_the_main_checkout_and_rm_keeps_foreign_worktrees`
- `isolation::rm_leaves_a_worktree_the_session_entered_by_path`
- `isolation::rm_removes_only_the_worktree_the_session_made`
- `isolation::unset_isolation_refuses_the_main_checkout_until_a_worktree_is_entered`
- `isolation::worktree_isolation_refuses_the_main_checkout_until_a_worktree_is_entered`

### `apps/cli/tests/background/limit.rs`: 2

Line 65: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `limit::a_hosted_session_waits_for_the_reset_and_goes_on`

Line 185: `Starting background service… / Couldn't start the background service: it exited with status 1 before it answered.`

- `limit::a_restarted_session_stays_on_the_account_it_moved_to`

### `apps/cli/tests/background/messaging.rs`: 10

Line 317: `called 'Option::unwrap()' on a 'None' value`

- `messaging::a_bypassing_receiver_holds_a_sender_that_does_not_bypass`
- `messaging::a_message_of_another_permission_class_waits_for_review`
- `messaging::a_peer_gets_the_message_and_its_sender_one_notice_when_it_is_next_idle`
- `messaging::a_receipt_goes_only_to_the_process_that_sent_the_message`
- `messaging::a_sender_is_told_that_a_held_message_is_released_or_expired`
- `messaging::a_sender_is_told_that_its_message_is_held_and_then_declined`
- `messaging::a_sender_is_told_that_its_message_is_refused`
- `messaging::a_sender_is_told_that_its_repeated_message_was_dropped`
- `messaging::a_subscription_is_made_only_when_asked_and_answered_once`
- `messaging::an_explicit_inbound_setting_wins_over_the_permission_classes`

### `apps/cli/tests/background/options.rs`: 8

Line 75: `assertion 'left == right' failed / left: "Starting background service…\nCouldn't start the background service: it exited with status 1 before it answered.\n"…`

- `options::an_appended_text_beside_an_agent_reaches_the_first_request`
- `options::options_on_either_side_of_bg_reach_the_first_request`

Line 266: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `options::folders_servers_plugins_prompts_and_tools_reach_the_first_request`

Line 299: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `options::an_option_of_several_words_takes_the_prompt_after_it`

Line 378: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `options::bypass_with_its_recorded_consent_reaches_the_session`

Line 470: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `options::a_usage_error_fails_the_session_not_the_launch`

Line 567: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `options::an_added_folder_that_is_not_trusted_ends_the_launch`

Line 644: `assertion 'left == right' failed / left: "\"look at the extra folder\" was read as a value of --add-dir, not as a prompt, so the session starts with no promp…`

- `options::a_prompt_taken_for_a_folder_is_named`

### `apps/cli/tests/background/remove.rs`: 5

Line 154: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `remove::a_failed_removal_is_forced_only_with_its_worktree_id_and_keeps_the_branch`
- `remove::rm_keeps_a_dirty_worktree_and_touches_no_sibling`
- `remove::rm_keeps_unpushed_work_until_the_discard_it_offered`
- `remove::view::ctrl_x_keeps_and_names_unpushed_commits_until_it_is_pressed_again`
- `remove::view::ctrl_x_stops_a_running_session_and_a_confirmed_one_removes_it_with_its_changes`

### `apps/cli/tests/background/reply.rs`: 5

Line 66: `assertion 'left == right' failed / left: Some(1) / right: Some(0)`

- `reply::a_command_from_the_view_runs_in_its_session`
- `reply::a_reply_from_the_view_is_the_idle_sessions_next_prompt`
- `reply::a_reply_that_its_session_does_not_take_is_typed_again`
- `reply::a_reply_to_a_busy_session_is_its_next_turn`
- `reply::a_reply_wakes_a_stopped_session`

### `apps/cli/tests/background/report.rs`: 7

Line 90: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `report::a_classification_sets_the_state_and_a_label_of_talk_is_not_taken`
- `report::a_done_job_works_again_without_a_helper_model`
- `report::a_session_is_classified_and_named_after_its_turn`
- `report::the_classifier_model_variable_changes_no_requests_model`
- `report::the_job_follows_its_session_after_clear`
- `report::the_label_stands_under_a_permission_prompt`
- `report::without_a_helper_model_or_a_prompt_nothing_else_is_asked`

### `apps/cli/tests/background/respawn.rs`: 5

Line 38: `assertion 'left == right' failed: ["respawn", "--all"] / left: (Some(1), "", "Starting background service…\nCouldn't start the background service: it exited …`

- `respawn::respawn_all_restarts_every_session_that_has_not_ended`

Line 63: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `respawn::respawn_refuses_a_conversation_another_process_has_open`
- `respawn::respawn_refuses_an_untrusted_or_gone_folder_and_ends_nothing_of_it`
- `respawn::respawn_restarts_one_session_under_its_id_and_leaves_the_other`

Line 983: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `respawn::a_launchs_options_count_again_after_a_respawn_a_wake_and_a_restart`

### `apps/cli/tests/background/restart.rs`: 11

Line 129: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `respawn::a_stop_during_a_respawn_of_its_session_ends_the_new_worker`
- `respawn::respawn_refuses_a_crashed_session_whose_conversation_another_process_took`
- `respawn::respawn_restarts_a_crashed_session_at_once_and_only_once`
- `respawn::respawn_takes_over_from_a_replacement_that_starts`
- `restart::a_replacement_that_cannot_start_is_tried_again`
- `restart::a_session_crashed_twice_keeps_its_one_turn_and_registers_each_worker`
- `restart::a_session_that_cannot_resume_is_given_up_with_what_it_printed`
- `restart::a_stop_or_the_services_end_cancels_a_pending_restart`
- `restart::a_terminated_worker_is_restarted_after_ten_seconds_with_the_same_id_and_no_request`
- `restart::an_attached_client_stays_through_a_restart`

Line 660: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `restart::a_session_whose_program_is_gone_is_given_up_with_the_reason`

### `apps/cli/tests/background/resume.rs`: 9

Line 236: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_resumed_free_conversation_keeps_its_id_and_waits_without_a_request`

Line 495: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_copy_whose_picker_was_left_is_given_up_when_its_restart_is_due`

Line 597: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_title_is_copied_into_a_new_session`

Line 648: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_conversation_another_process_holds_is_copied_not_written`

Line 1040: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_fork_of_a_free_conversation_is_copied_without_a_note`

Line 1069: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_job_folder_without_a_record_does_not_hold_the_conversation`

Line 1097: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::an_unacknowledged_resume_gives_the_job_back`

Line 1240: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_resume_to_another_provider_waits_for_consent`

Line 1306: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `resume::a_prompt_for_an_obsolete_route_is_neither_sent_nor_rerouted`

### `apps/cli/tests/background/safe_mode.rs`: 1

Line 60: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `safe_mode::a_background_session_keeps_the_mode_of_its_launch`

### `apps/cli/tests/background/worktree.rs`: 5

Line 290: `assertion 'left == right' failed / left: Some(1) / right: Some(0)`

- `worktree::a_restarted_worktree_session_runs_in_its_worktree_again`

Line 336: `assertion 'left == right' failed / left: Some(1) / right: Some(0)`

- `worktree::a_worktree_goes_along_with_the_other_options`

Line 365: `assertion 'left == right' failed / left: Some(1) / right: Some(0)`

- `worktree::a_woken_worktree_session_runs_in_its_worktree_while_it_exists`

Line 443: `assertion 'left == right' failed / left: Some(1) / right: Some(0)`

- `worktree::a_session_that_entered_a_worktree_is_woken_in_it_also_after_clear`

Line 593: `assertion 'left == right' failed: Starting background service… / Couldn't start the background service: it exited with status 1 before it answered. / left: S…`

- `worktree::a_worktree_session_waits_at_its_permission_prompt_for_an_attached_client`

### `apps/cli/tests/common/shell.rs`: 23

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 311 ms (step 1), key:Enter at 500 ms…`

- `limit::a_paused_session_handed_over_goes_on_on_the_account_it_moved_to`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 302 ms (step 1), key:Enter at 489 ms…`

- `slash::a_backgrounded_sessions_permission_mode_survives_a_stop_and_a_wake`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 297 ms (step 1), key:Enter at 485 ms…`

- `slash::a_handed_over_session_is_told_of_a_monitor_with_the_next_request`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 303 ms (step 1), key:Enter at 492 ms…`

- `slash::a_handed_over_session_is_told_of_the_work_that_ended_with_the_shell`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(15.0))])]; last writes: text at 2034 ms (step 10), key:Enter at 220…`

- `slash::a_handed_over_session_keeps_a_folder_of_the_shell_and_asks_for_the_rest`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(10.0))])]; last writes: key:Down at 1287 ms (step 4), key:Enter at …`

- `slash::a_handed_over_session_keeps_a_rule_of_the_shell_and_asks_for_the_rest`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(9.0))])]; last writes: text at 857 ms (step 4), key:Enter at 1046 m…`

- `slash::a_handed_over_session_keeps_the_effort_of_the_shell`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 304 ms (step 1), key:Enter at 507 ms…`

- `slash::a_handed_over_sessions_job_record_holds_no_credential`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 292 ms (step 1), key:Enter at 481 ms…`

- `slash::a_handed_over_turn_keeps_its_hooks`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(20.0))])]; last writes: key:Enter at 2780 ms (step 14), key:Escape …`

- `slash::a_rule_of_the_launch_deleted_in_the_shell_does_not_go_along`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(7.0))])]; last writes: text at 301 ms (step 1), key:Enter at 459 ms…`

- `slash::background_after_a_call_keeps_its_result_and_asks_again`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(7.0))])]; last writes: text at 314 ms (step 1), key:Enter at 495 ms…`

- `slash::background_during_a_reply_asks_for_all_of_it_again`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 290 ms (step 1), key:Enter at 479 ms…`

- `slash::background_hands_the_session_to_the_service`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 300 ms (step 1), key:Enter at 488 ms…`

- `slash::background_leaves_the_task_list_behind`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(14.0))])]; last writes: text at 4498 ms (step 9), key:Enter at 4688…`

- `slash::background_leaves_a_prompt_behind_while_its_hook_looks_at_it`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(8.0))])]; last writes: key:Enter at 491 ms (step 2), text at 885 ms…`

- `slash::background_sends_a_pasted_picture_as_its_marker`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 296 ms (step 1), key:Enter at 484 ms…`

- `slash::background_while_a_call_runs_leaves_the_call_behind`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 302 ms (step 1), key:Enter at 491 ms…`

- `slash::background_while_a_turn_runs_asks_again_in_the_background`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 301 ms (step 1), key:Enter at 489 ms…`

- `slash::background_while_an_announced_call_runs_asks_again`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 322 ms (step 1), key:Enter at 509 ms…`

- `slash::bg_with_a_prompt_delivers_it_to_the_background_session`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(8.0))])]; last writes: text at 299 ms (step 1), key:Enter at 485 ms…`

- `slash::bg_with_a_prompt_waits_for_the_running_turn`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(6.0))])]; last writes: text at 305 ms (step 1), key:Enter at 493 ms…`

- `slash::the_prompt_given_with_the_command_comes_before_the_notices`

Line 1374: `steps failed: [Object([("reason", String("required wait did not match")), ("step", Number(19.0))])]; last writes: key:Down at 3024 ms (step 13), key:Enter at…`

- `slash::what_the_person_set_is_in_no_file_others_can_read`

### `crates/ryuzi-engine/src/adapters/output/daemon.rs`: 2

Line 1446: `called 'Result::unwrap()' on an 'Err' value: Custom { kind: PermissionDenied, error: "the file belongs to another user" }`

- `what_a_shell_handed_over_is_private_and_sealed`

Line 1648: `called 'Option::unwrap()' on a 'None' value`

- `a_session_names_itself_as_its_peers_list_it`

### `crates/ryuzi-engine/src/adapters/output/daemon/inbox.rs`: 29

Line 1081: `called 'Option::unwrap()' on a 'None' value`

- `a_full_inbox_refuses_an_extra_reader_without_blocking_a_turn`

Line 1108: `called 'Option::unwrap()' on a 'None' value`

- `an_inbox_line_is_bounded_even_when_the_last_chunk_contains_its_newline`

Line 1133: `called 'Option::unwrap()' on a 'None' value`

- `malformed_frames_do_not_deliver_or_prevent_the_next_complete_message`

Line 1179: `called 'Option::unwrap()' on a 'None' value`

- `a_connection_has_a_line_budget_and_keeps_the_first_fifty_deliveries`

Line 1202: `called 'Option::unwrap()' on a 'None' value`

- `silent_and_authenticated_partial_writers_both_time_out`

Line 1222: `called 'Option::unwrap()' on a 'None' value`

- `shutdown_joins_every_reader_even_with_an_open_writer`

Line 1241: `called 'Result::unwrap()' on an 'Err' value: Custom { kind: PermissionDenied, error: "the file belongs to another user" }`

- `a_peer_that_does_not_read_cannot_block_a_send_past_its_deadline`

Line 1269: `called 'Option::unwrap()' on a 'None' value`

- `a_message_larger_than_the_pipe_buffer_arrives_whole`

Line 1280: `called 'Option::unwrap()' on a 'None' value`

- `pending_notices_reserve_space_before_accepting_another_request`

Line 1301: `called 'Result::unwrap()' on an 'Err' value: Custom { kind: PermissionDenied, error: "the file belongs to another user" }`

- `a_busy_reply_pipe_cannot_accumulate_unbounded_refusals_or_hold_shutdown`

Line 1328: `called 'Result::unwrap()' on an 'Err' value: Custom { kind: PermissionDenied, error: "the file belongs to another user" }`

- `a_key_with_a_malformed_or_recycled_process_start_is_unusable`

Line 1355: `called 'Option::unwrap()' on a 'None' value`

- `a_message_and_its_one_idle_reply_pass_between_two_inboxes`

Line 1388: `called 'Option::unwrap()' on a 'None' value`

- `a_full_inbox_tells_the_sender_of_what_it_drops`
- `a_receipt_goes_to_no_other_process_and_causes_none`
- `a_receipt_outlives_the_conversation_that_sent_the_message`
- `a_session_that_exits_still_owes_its_receipts`
- `what_becomes_of_a_message_is_told_to_the_inbox_it_came_from`

Line 1516: `called 'Result::unwrap()' on an 'Err' value: "--messaging-socket-path: bound \\\\.\\pipe\\ryuzi-<id> but could not publish its auth key (EACCES); peers could…`

- `a_session_at_an_explicit_pipe_waits_for_no_receipt`

Line 1527: `called 'Option::unwrap()' on a 'None' value`

- `only_a_sealed_frame_is_its_persons_reply`

Line 1560: `called 'Option::unwrap()' on a 'None' value`

- `a_reply_that_is_not_taken_is_given_back`

Line 1600: `called 'Option::unwrap()' on a 'None' value`

- `writers_that_close_at_once_lose_no_message`

Line 1624: `called 'Option::unwrap()' on a 'None' value`

- `the_child_token_is_kept_and_the_key_is_private`

Line 1652: `called 'Option::unwrap()' on a 'None' value`

- `only_a_live_key_vouches_for_an_inbox`

Line 1739: `called 'Option::unwrap()' on a 'None' value`

- `publishing_removes_only_ended_processes_keys`

Line 1753: `called 'Result::unwrap()' on an 'Err' value: "--messaging-socket-path: bound \\\\.\\pipe\\ryuzi-<id> but could not publish its auth key (EACCES); peers could…`

- `a_served_explicit_pipe_is_refused_and_kept`

Line 1778: `called 'Option::unwrap()' on a 'None' value`

- `a_notice_waits_for_what_the_session_still_holds`

Line 1823: `called 'Option::unwrap()' on a 'None' value`

- `a_request_ends_with_the_conversation_that_made_it`

Line 1845: `called 'Option::unwrap()' on a 'None' value`

- `a_session_that_refuses_by_its_exit_owes_no_notice`

Line 1866: `called 'Option::unwrap()' on a 'None' value`

- `a_session_that_exits_holding_a_message_has_exited`

### `crates/ryuzi-engine/src/adapters/output/daemon/windows.rs`: 2

Line 2217: `called 'Result::unwrap()' on an 'Err' value: Custom { kind: PermissionDenied, error: "the file belongs to another user" }`

- `a_held_lock_is_private_to_the_service_user`

Line 2500: `Some(Unreachable(Custom { kind: Other, error: "no service lock" }))`

- `a_launch_longer_than_the_service_reads_says_so`
