# 0068. Run Stop command hooks after the last reply of a print Turn

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: parity (agent's call)
- Deviates from reference: yes: `HOOK_OUTPUT` is always sent where the comparator had a switch
- Spec: f10/R1
- Amends: none
- Amended by: none
- Superseded by: none

## Context

None recorded.

## Decision

In print mode the command handlers of the Stop event in the user, project and local settings run after the last reply of a Turn, when the reply leaves no tool call to run; project and local settings follow ADR 0052's trust rule and the user's file always runs. A plugin's Stop handlers are not read, and a notification's Turn runs no Stop hook. The order is the user's handlers, then the project's, then the local's. A Stop invocation receives `session_id`, `transcript_path`, `cwd`, `prompt_id`, `permission_mode`, `effort`, `hook_event_name` `Stop`, `stop_hook_active` (false at first, true after a block), `last_assistant_message` (the reply's text trimmed, left out when blank), `background_tasks` (the background shell commands still running: id, type `shell`, status `running`, description and command cut at 1000 UTF-16 units with an ellipsis and the rest count) and `session_crons` `[]`. Before the hook runs, background commands that ended are taken up, so it hears only of what still runs.

A handler's exit status 2 with stderr blocks the reply, unless its stdout is blank and its stderr names a missing script; the block text is `[{command}]: {stderr}` or `No stderr output`, with the same 50,000-character limit and cut as a tool hook. At exit 0 a JSON `{"decision":"block","reason":"..."}` blocks with the reason, or `Blocked by hook` when empty; the JSON answer is read only after trimming and only at exit 0. `{"continue":false}` ends the Turn with no continuation and wins over blocks. Other exits, answers, timeouts and missing commands do not block. Every handler runs; each block is kept. A blocking Stop run records its blocks as a plain user message holding one text block for each blocking handler, each the reminder of `stop_reminder` and `stop_feedback`, opens it with `HOOK_OUTPUT`, and sends one further request carrying that reminder. The reminder is recorded in the Session as that user message; stream-json also writes a synthetic `user` record for each block with `isSynthetic` true, without needing `--include-hook-events`; hook-event records follow that flag as other events do. `HOOK_OUTPUT` is always sent where the comparator had a switch.

The consecutive-block cap is 8 (`STOP_BLOCK_CAP`): a ninth consecutive block in a Turn ends the Turn with the last reply and a warning, instead of sending another request. A tool round since the previous block resets the count. `RYUZI_STOP_HOOK_BLOCK_CAP` changes the cap; an integer that parses and is positive replaces it, zero or less switches the cap off, and any other value leaves 8. The warning is `stop_cap_warning` recorded as a stream-json `system`/`informational` record with level `warning`; text and json output show nothing. When `--max-turns` is reached by a block, the Turn ends with the max-turns end and no further request. As a consequence, a Stop hook that always blocks while the Model runs a tool between its replies is not bounded unless `--max-turns` or a budget is given: this is the comparator's rule, and the hook is the person's own.

**Amended 2026-12-19 — plugin Stop handlers in print mode.** Print mode also reads the Stop command handlers of loaded plugins under [ADR 0052](0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md). They join the settings handlers after the settings files in the same Stop run. The comparator's hook registration in `chunk-apeq4vjx.js` includes Stop in `frn` for enabled plugins. `apps/cli/tests/print/hooks.rs::plugin_hook_installed_turn_events` checks the installed handler. Order across settings and plugins remains unmeasured.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: `tests/fixtures/extensions/stop-hook-print.json` and the Stop run of `tests/fixtures/extensions/subagent-stop-and-stop-print.json`, replayed by `apps/cli/tests/print/stop.rs` (`hk_stop`, `nine_blocks_in_a_row_end_the_turn`, `the_cap_follows_the_environment`, `a_tool_round_starts_the_count_again`, `max_turns_ends_a_blocked_turn`, `stream_json_with_hook_events`, `stream_json_without_hook_events`, `each_prompt_starts_inactive`, `a_notification_turn_runs_no_stop_hook`, `an_ended_background_command_is_no_longer_listed`, `two_blocks_share_one_message`, `continue_false_wins_over_a_block`, `json_block_has_no_command_prefix`, `a_missing_script_is_not_a_block`, `trusted_sources_run_in_order`, `untrusted_sources_are_withheld`, `h2_subagent_stop`); the offline tests in `crates/ryuzi-engine/src/application/hooks.rs` and `crates/ryuzi-engine/src/adapters/output/hooks.rs`. Not measured (reading chosen from the comparator's code where noted): the stream-json positions, the cap's existence in print mode, reset and warning form, `--max-turns` reached by a block, JSON answers, several blocking handlers, `last_assistant_message` for replies with several text blocks, background tasks, `stop_hook_active` after a tool round, the missing-script exception and limit, project and local order, an interrupt during a Stop run, one run and one repeat, and the open points in the compatibility register.
