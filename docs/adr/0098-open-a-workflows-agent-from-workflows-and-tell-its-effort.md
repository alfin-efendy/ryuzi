# 0098. Open a workflow's agent from /workflows and tell its effort

- Status: accepted
- Date: 2026-12-26
- Decided by: the implementer, on the owner's report of 2026-12-26 that a sub-agent cannot be opened in the workflow view and that the Model and the effort must show there; the member `effort` by the orchestrator under the owner's delegation
- Kind: parity for the recorded keys; deliberate difference for the rest
- Deviates from reference: yes: an agent's row tells its effort, a run's snapshot keeps it, an agent's view is Ryuzi's own sub-agent view, and the hint of a phase without an agent names no Enter
- Spec: f12-background-and-delegated-work/R71
- Amends: none
- Amended by: none
- Superseded by: none

## Context

`/workflows` listed runs and showed a run's phases and agents (ticket f12-background-and-delegated-work/32), but no agent could be chosen and Enter did nothing there. An agent's row named its Model and not its effort, although a call's `effort`, its agent type and the variables can each choose one ([ticket 48](../specs/2026-12-18-f12-background-and-delegated-work/tickets/48-workflow-model.md)).

`tests/fixtures/background/workflow-browser-120x40.json` records how the reference moves into a run's agents (`wb-d-phases`: right, right-left; `wb-w-detail`: enter, enter-escape; `wb-d-many`: enter, back) and that its footer then says `Enter to view`. It does not record the agent's own view, and its rows never tell an effort. The reference's source has a view of its own there, with a prompt, a list of tool calls and an outcome (chunk-s7w16ns0.js). Ryuzi already has a view of a directly started sub-agent (R8), laid out from what the agent was asked, said and did.

## Decision

**The keys.** In a run's view Right or Enter moves from the chosen phase to its first agent, whose row takes the pointer from the phase's; Up and Down choose an agent; Enter opens it. Esc and Left go back one level at a time: the agent, its phase's agents, the phases, the list, out of the panel. Ctrl+C pressed twice does what Esc does, as it did. In an agent's view Up, Down, PageUp, PageDown, Home, End and the wheel scroll, as in the other panels that show a text, and Ctrl+O shows each call in full, as in the transcript. The hint of each level names the keys that do something there, and only those: a phase that ran no agent yet has no `Enter to view`, where the reference keeps it, and a conversation that fits has no key to scroll.

**What an agent's view shows.** Its label; whether it is queued, running, done, failed or stopped, and `cached` for a call given a result an earlier run saved; its type, Model, effort, worktree, time and tokens, each once it is known; its task as the script gave it, without the frame the agent is given it in; and its conversation, laid out by the code that lays out a directly started sub-agent's. The answer of an agent whose call names a `schema` shows as its last reply. A call that failed before an agent started tells no type: its error names what was refused. The view opens at the end and follows it, and holds its rows once scrolled up, also when Ctrl+O or another width lays them out anew. An agent without a conversation opens too: the view says that it has not started, never started, that none was kept, or that it could not be read and why, and shows the previews of its task and its result, and why it failed. A row wider than the terminal goes on on the next, and the hint leaves out the keys that do not fit, but not how to go back.

**Where the conversation comes from.** The panel reads `agent-<id>.jsonl` in the run's folder, for a run of this process as for one a snapshot tells of. The journal gets each message before the agent goes on, so a running agent is followed message by message, not word by word. The file is looked at again only when its length or its time changed, and then only what was added to it is read and laid out (`journal::Follow`); a file that does not just go on is read as a whole. The run ID and the agent IDs of a snapshot, and the agent IDs that a resumed run takes from its journal, name files only when they are made of letters, digits, `-` and `_`, so that no snapshot leads out of its Session's folder. A cached call shows the conversation of the agent that gave its result, which stands in the same folder because a resumed run keeps its ID; that agent's type, the Model ID its requests named and its effort come from its `agent-<id>.meta.json` (ADR 0096, ADR 0097), since the run's row names the Model of the Session that took the run up again.

**The effort.** An agent's row tells its effort after its Model (`Opus 5.5 · high effort`), and so does its view. The level is the one its requests carry: the Provider's adapter answers for the Model the agent runs on and the level it asks for (`Provider::effort_sent`), with the function that chooses the level it sends. It is asked as the agent starts, so an agent that waits tells none, and the agent keeps it to its end (ADR 0096). The row, the snapshot and the agent's metadata are told the one answer. A Model without levels, a call that asks for none and an adapter that does not tell give none: nothing is guessed. The snapshot keeps the level as the member `effort` of the agent's entry, after `model`, and leaves it out when there is none. An older snapshot loads as before and tells none.

## Options not chosen

- **The reference's own agent view**, with its prompt, its tool calls and its outcome in sections. It would be a second view of a sub-agent beside R8's, and nothing records it.
- **The transcript's place for the conversation**, as R8's view takes it, with the panel under it. The panel's view works alike in the fullscreen and the classic renderer and leaves the composer out, since no message reaches a workflow's agent. It draws the replies without the transcript's colours.
- **Keeping what a running agent says in memory**, as R8's view does. It would show a Write or an Edit with its changed lines, but not an agent of an earlier process, and a long run of many agents would hold every conversation twice.
- **The effort the call or the variables chose.** It names a level where the request carries none, and misses the one an agent type sets.

## Consequences

- A Write or an Edit in the view is told from the call's own input, as the run keeps no copy of the file: a Write shows its file and the lines it wrote, also where it replaced others, and an Edit its file, the lines it took out and those it put in, without their numbers, which the input does not name. An Edit of every match shows one of them and says `at every match`. A change of a notebook shows its cell and the words of its result. What the record keeps of a call beside its result, such as the size of a page or that a hook blocked the call, tells how the call shows, as in a directly started sub-agent's view.
- A further message costs the same however long the conversation is. Its first look, another width and Ctrl+O still lay out all of it, up to a tenth of a second for each MB, and calls with no reply and no change between them are one entry, which is laid out as a whole when one joins it.
- The row of a cached call among a run's agents names the Model of the Session that took the run up again, while its view names the one its agent ran on.
- Where a Session keeps no journal, its workflows' agents open without a conversation.
- The recorded rows of `/workflows` are compared with the effort added after the Model.
- Stopping, pausing, restarting, filtering and saving stay unbuilt (F02), and so do the keys j, k and Space.

**Note 2026-12-29 (tickets f12-background-and-delegated-work/88 and f12-background-and-delegated-work/89).** Stopping, pausing, resuming and saving a run are built, and so are stopping, restarting and filtering its agents. The keys j, k and Space are not. The view of an agent keeps its own keys, so p and s do nothing there.

## Evidence

- Recording: `tests/fixtures/background/workflow-browser-120x40.json`, the screens named above.
- Terminal tests, `apps/cli/tests/terminal_workflow.rs`: `a_runs_agents_are_chosen_with_the_recorded_keys`, `an_agent_of_a_running_workflow_opens_and_is_followed_to_its_end`, `an_agent_of_a_finished_run_opens_in_a_session_taken_up_again`, `a_cached_agent_of_a_resumed_run_tells_the_effort_it_ran_at`, `an_agent_keeps_the_effort_it_started_at`, `an_agent_that_wrote_and_answered_by_a_schema_shows_both` and `a_long_conversation_scrolls_and_a_resize_lays_it_out_again`.
- Unit tests, `apps/cli/src/adapters/input/tui/conversation/workflow_browser/tests.rs` and `apps/cli/src/adapters/input/tui/conversation/workflow_browser/agent/tests.rs`; `crates/ryuzi-engine/src/adapters/output/journal/follow.rs` for the file that grows, and `a_record_names_no_run_or_agent_by_a_path` in `crates/ryuzi-engine/src/application/tools/workflow/agents/tests/records.rs`.
- The level: `apps/cli/tests/print/workflow_agent_types.rs::the_snapshot_keeps_the_effort_each_agents_requests_carry` compares the snapshot with what each agent's request carried.
- Source: chunk-s7w16ns0.js, the view of an agent with the headings `Prompt` and `Activity`.
