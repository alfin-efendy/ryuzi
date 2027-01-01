# 0091. Run print mode's background sub-agents beside the main conversation

- Status: accepted
- Date: 2026-12-21
- Decided by: under owner delegation (ticket f12-background-and-delegated-work/39)
- Kind: parity (agent's call)
- Deviates from reference: no
- Spec: f12-background-and-delegated-work/R3
- Amends: 0066
- Amended by: none
- Superseded by: none

## Context

ADR 0072 queued print mode's background sub-agents and ran them one after another once the launching Turn had ended, where the comparator runs each from its Agent call on, beside the main conversation and beside the other sub-agents. Ticket 38 moved the shell's launcher of background sub-agents into the engine (`crates/ryuzi-engine/src/application/driver/launcher.rs`): each sub-agent runs on a thread of its own with Actions of its own, charges the Session's running total and hands its end to the main conversation's Actions. The recording `tests/fixtures/background/print-concurrency-print.json` measured the comparator's print mode with sub-agents held and released at chosen moments.

## Decision

Print mode starts each background sub-agent (an Agent call with `run_in_background` true or left out) at the call that launches it, with the engine's launcher: on Actions of its own (`Actions::next_agent`), on Effects of its own, with the Turn's tool hooks and on the Provider, account and Model that answer the Turn at that moment, a fallback's after a fallback (`Outgoing::launching`). A fork launched in the background, as every Agent call is while `RYUZI_FORK_SUBAGENT` is set, starts the same way and carries the answering request's context (`subagent-types-print.json`, fork-set and fork-set-bg). The call answers at once with the launch text, as before. Its end does not wait for the Actions' lock that the running Turn holds: it arrives on the main conversation's Actions (`Actions::arrival`) and is taken up between their steps, as a background command's end is (`Actions::take_up_ends`). Five observations of the recording decide the order:

1. A sub-agent's request goes out beside the main conversation's follow-up and beside another sub-agent's request (two-held: three requests out together; two-children).
2. An end taken up while the Turn runs is told at once (its task records before the next record of the Turn) and carried by the Turn's next request, after that request's tool results, when one is still to go (in-turn-tool); otherwise it is the prompt of a Turn after the Turn (in-turn-text). Ends waiting together when the wait picks one go in one request, each a block of one message (two-children). Each end is told once.
3. The launching Turn's result is held only while a sub-agent still runs when the Turn ends, and is written before the next result that is not held; its `duration_ms` is the Turn's own time, whatever the hold (after-short, after-long, in-turn-text; the comparator's `ZOl`).
4. The launching Turn's Stop hooks run at its end while its sub-agents still run, and the request a blocking Stop hook asks for goes out before a held sub-agent ends (stop-mark, stop-block).
5. With stream-json input, a record piped with the first is answered before a sub-agent's notification, and the run waits for the sub-agents still running and runs their notification Turns even after stdin has ended (input-held, input-early). An open input pipe does not block a notification. A result held while a sub-agent runs stays held once stdin has ended.

Accounting: each reply of a sub-agent is charged to the Session's running total as it comes (ticket 38), so it counts against `--max-budget-usd`; the run's usage by Model counts it once its end is told (`Launched::usage`, `Stats::usage`), the launching Turn's own usage does not. A Turn that reaches the budget stops the sub-agents still running, with the comparator's line on stderr (`Budget limit reached ($T of $B); stopping background agents.`, the total in cents) and their stop's task records before the Turn's error result (budget-within). A notification Turn already at the budget ends with the error result without sending another request (budget-after). A sub-agent's tool uses are told with its end (task_progress before task_updated), and the calls it was denied join the denials of the result written after its end (not measured).

The shell keeps its own use of the launcher: it hands its sub-agents over once the Turn has ended, and their ends reach its Actions under their lock. Print mode waits outside the Actions lock. The idle wait ceiling of D22 applies to monitors and background sub-agents. A Bash Task keeps its own deadline. At shutdown print mode cancels and joins any workers still running, including those removed from Actions by TaskStop.

It amends ADR 0066, whose dated note of 2026-12-21 records that the shell offers the Agent tool.

**Amended 2026-12-22 (the shell starts its background sub-agents at their calls).** The sentence above that the shell hands its sub-agents over once the Turn has ended no longer holds (dogfood finding 2026-12-22 22:30: three sub-agents launched early in a long Turn sent nothing until it ended, and the footer listed none while it ran). The comparator's shell starts a background sub-agent at its call, as its print mode does: its code launches the sub-agent without waiting for it in either mode (chunk-g998fret.js, the `async_launched` branch), `subagent-escape-120x40.json` run-1 answers the sub-agent's request while the main conversation's follow-up is held, and `background-controls-120x40.json` busy-agent-once lists a running sub-agent in the footer while a Turn runs. The shell now does the same: the engine hands each background sub-agent over at its call (`Handle::hand_over_agents_at_launch`, `launcher::hand_over`) with the `Outgoing` of the Model that answers the Turn then (`Outgoing::launching`), and the shell launches it at once and lists it in the footer. The launch rows (`↓ to manage`, and the one row for several launches) are still drawn once the Turn has ended, and a launch while no Turn has run yet stays queued until the shell launches it, as /subtask's fork does. Unchanged: a sub-agent's end reaches the shell's Actions under their lock once no Turn holds them, and the shell notifies once the Turn has ended (interactive.json, narrowed.interactiveNotificationTurn).

**Amended 2027-01-01 (a pending wake-up).** While a scheduled wake-up keeps a print run open, the ceiling stops no sub-agent and no workflow. It counts again once no wake-up is pending. The reference changed this in 2.1.354 ("Fixed `claude -p` stopping background subagents and workflows after 10 minutes while a scheduled wakeup still kept the run open"). Until f12-background-and-delegated-work/107 lands, print mode stops them as 2.1.337 did.

## Options not chosen

Keeping ADR 0072's queue was not chosen: the comparator's order differs in every observation above. Delivering an end through the Actions' lock, as the shell does, was not chosen for print mode: the running Turn holds that lock, so no end could reach a request of the Turn.

## Consequences

ADR 0072 is superseded. Not built here, named in R3's ledger row: a record piped with the first joins the launching Turn's next request in the comparator (f01's mid-turn input; Ryuzi answers it in the Turn after, keeping its order before the notification); the comparator writes the sub-agent's own records (f01's), an empty result for each notification joined into another's Turn (f01's), and the hook records and the Stop run after a notification Turn (f10's). The budget poll while print mode waits is still missing. A sub-agent's permission questions are not asked in print mode, as before.

## Evidence

Evidence: fixture `background/print-concurrency-print.json` (cases in-turn-text, in-turn-tool, after-short, after-long, two-children, two-held, stop-mark, stop-block, input-held, input-early, budget-after, budget-within; comparator 2.1.337, sha256 prefix 22c67de30d21ccd5); offline tests `apps/cli/tests/print/concurrency.rs`, `apps/cli/tests/print/agents.rs`, `apps/cli/tests/tool_loop/agent.rs` (`two_launches`, `a_launched_sub_agent_starts_at_its_call`, `a_notification_turn_with_a_tool_call_carries_another_sub_agents_end`, `a_foreground_sub_agent_runs_beside_a_launched_one`), `apps/cli/tests/tool_loop/agent_types.rs` (`with_the_fork_variable_set_every_sub_agent_runs_in_the_background`), `crates/ryuzi-engine/src/application/driver/tests/launcher.rs` (interruption, TaskStop and shutdown) and `crates/ryuzi-engine/src/application/tools.rs` (`a_launched_sub_agents_end_is_carried_by_the_next_request_of_a_running_turn`, `each_launch_is_started_at_its_call`); the comparator's code `chunk-f1eyh2mj.js` (`ZOl`) and `chunk-jweyq8hm.js` (`F_`, `heldBackResults`). The amendment of 2026-12-22: `apps/cli/tests/terminal_agent_commands.rs` (`a_background_sub_agent_runs_beside_its_launching_turn`), fixtures `background/subagent-escape-120x40.json` (run-1) and `terminal/background-controls-120x40.json` (busy-agent-once), and the comparator's code `chunk-g998fret.js` (`async_launched`).
