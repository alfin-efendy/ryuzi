# 0070. Offer the Monitor tool to print mode's main conversation and judge it as Bash judges its command

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: parity (agent's call)
- Deviates from reference: yes: Monitor is offered only to print mode's main conversation, and a call with `ws` alone is refused in Ryuzi's own text
- Spec: none
- Amends: none
- Amended by: 0090
- Superseded by: none

## Context

None recorded.

## Decision

`Monitor` is a deferred tool of print mode's main conversation alone: while tool search is on, the first request does not list it, `ToolSearch` with `select:Monitor` loads it, and from then on it is listed in name order; a Model without tool search gets it listed with the other built-in tools, and the interactive shell, a sub-agent and a run with no shell are offered none. A whole-tool deny rule for `Monitor` removes it as any tool, and a deny rule that covers `Bash` removes it too, as a tool not among those available. A whole-tool ask rule for `Monitor` asks. Otherwise its call is judged as Bash judges the command, with each allow rule for the whole `Monitor` tool standing in the place of one for the whole `Bash` tool, which does not let a monitor run; a whole-tool ask rule for `Bash` asks afterwards, and deny rules refuse as always. Where nobody can be asked, print mode refuses with the Bash decision's own text, except `monitor::ASKS_AS_BASH` where the rule that asks before the whole Bash tool keeps a command from running that Bash's decision lets run and `monitor::NEEDS_APPROVAL` for a command no rule allows. A refused call is an error result without the `<tool_use_error>` wrapper and is listed in `permission_denials`; an input refusal lists none.

The call checks its input before that decision: `description` is required; `timeout_ms` defaults to 300000, lies from 1000 to 3600000 and counts as at most 600000 in print mode, a numeric string counting as its number; exactly one of `command` and `ws` is given; an empty `command` counts as none; a `command` with a control character other than tab and line feed gets Bash's text; `ws` alone is refused in Ryuzi's own text. The command starts as a background Bash command starts, with the same shell, working directory, output file and task ID form (`b` and eight characters of a-z0-9).

Only standard output becomes events; standard error goes to the output file alone, each line after `[stderr] `. Lines are trimmed and empty ones dropped; a line over 500 UTF-16 units is cut and ends `...(truncated)`. The first waiting line opens a 200 ms window, whose lines join with a line feed into one event cut at 3000 UTF-16 units with `\n...(truncated)`; a line without its line feed waits. A monitor may send 10 events, and one more for every whole 2000 ms since its start, never holding more than 10: a group without budget is left out and counted, the next sent group follows `monitor::suppressed(count)` as an event of its own that costs no budget, leaving out begins anew after 6000 ms without a group or a full budget, and more than 30 s of suppression stops the monitor as at expiry with `monitor::too_much(count, seconds)`. An event is a notification with summary `monitor::event_summary(description)` and the escaped event text, carried by a running Turn's next request as a system message after the tool results or else starting a notification Turn of its own, in order, also when several wait; the event writes no task record, the notification Turn's origin has no `runId`, and the monitor keeps running.

When the command exits, the lines still waiting are taken at once, a last line without a line feed included: with budget they go into the last notification as its `<event>` and are no event of their own; without budget they are dropped, and no suppression notice is sent (with budget and an open count the notice goes first). The last notification's summary is `monitor::end_summary`, with status completed for exit 0 and failed otherwise; the output file ends `\n[exited with code N]\n`. At the timeout the waiting lines are sent as an event, `monitor::expired` is sent as an event that costs no budget, and the monitor is stopped as `TaskStop` stops it: the output file ends `\n[killed]\n`, `stream-json` writes `task_updated` killed, `task_notification` stopped with the description alone and `background_tasks_changed`, and no last notification follows. Each monitor has a keeper of its own that stops the command at its timeout or after too much output while the rest of the program is busy; the notice and the stream records of the stop are written at the Turn's next look, and nothing written after the timeout is told. `TaskStop` ends a monitor as it ends a background command, sends nothing more and print mode does not wait for it. After the last Turn print mode waits while a monitor runs or a notification is undelivered, bounded by 600000 ms per monitor, and an interrupt ends the wait.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: the comparator recordings `bg-monitor-print.json`, `bg-select-print.json`, `bg-output-search-print.json` and `bg-monitor-tty-120x40.json`, the measurement of this stage (cases `perm-*`, `refusals`, `cap`, `expiry`, `expiry-silent`, `burst`, `trim`, `trunc`, `rate`, `fail`, `silent`, `stderr`, `escape`, `stop`, `midturn`, `wait`) and evidence `7076caf7-8c7c-4ce1-99ef-7b361ea82479`; offline tests `monitor_is_a_deferred_tool_of_print_modes_main_conversation`, `monitor_is_not_offered_or_found_without_a_shell`, `monitor_refuses_an_input_its_schema_refuses_before_any_decision`, `monitor_is_decided_as_its_command_with_its_own_rule_in_the_whole_bash_rules_place`, `a_monitors_lines_are_events_in_order_and_its_end_comes_last`, `a_monitor_is_stopped_at_its_timeout_with_one_notice`, `a_monitor_that_prints_too_fast_tells_what_it_left_out_and_is_stopped`, `one_of_two_monitors_expires_and_the_other_goes_on`, `task_stop_ends_a_monitor_and_nothing_follows`, `a_watched_command_is_stopped_at_its_timeout_while_nothing_looks` and the print tests in `apps/cli/tests/print/monitor.rs`. Open: the differences, not-measured points and readings chosen in the compatibility register.
