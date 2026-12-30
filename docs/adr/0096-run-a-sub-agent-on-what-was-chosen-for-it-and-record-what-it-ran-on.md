# 0096. Run a sub-agent on what was chosen for it and record what it ran on

- Status: accepted
- Date: 2026-12-26
- Decided by: under owner delegation (dogfood finding: the shell's agents ran on the Session's Model and effort whatever their calls named, and nothing told which)
- Kind: parity and deliberate difference, given per part below (agent's call)
- Deviates from reference: yes: a sub-agent's metadata names the effort its requests carry also when nothing asked for one, and the Model ID beside a family the call named, the `/tasks` rows name the effort beside the Model, a resumed sub-agent keeps the effort level it started on, and what tells of a stopped sub-agent, or of a failed one that ran within its call, names the worktree kept for it
- Spec: f12-background-and-delegated-work/R12; f12-background-and-delegated-work/R13; f12-background-and-delegated-work/R61
- Amends: 0066
- Amended by: 0100
- Superseded by: none

## Context

Print mode applied an Agent call's `model`, `effort` and `isolation`. In the shell:

- The tool's description said that the three do not work, and `isolation` was refused in a git repository. The Model and the effort a call named did go out to the Anthropic adapter.
- The metadata of every agent said that it ran on the Session's Model and that its call named nothing, and the rows that name an agent's Model named the Session's.

In both modes:

- The OpenAI and OpenCode Go adapters took a level of its own from a short helper's request alone, so a sub-agent's chosen effort was dropped there.
- An agent file's `model`, `effort` and `isolation` were ignored (ADR 0066), where a `--agents` definition's applied.
- Nothing recorded the effort a sub-agent's requests carried. A sub-agent that named none followed the Session's Model and effort of the moment, also in the middle of its run and when a message resumed it.

The shell read the agent files once, at its launch. Print mode kept nothing of an Agent tool's sub-agent on disk.

## Decision

**What a sub-agent runs on (parity).** The call's `model`, `effort` and `isolation`, else its type's, else the sub-agent variables, in the recorded order (`subagent-model-print.json`), hold in the shell as in print mode. An agent file's `model`, `effort` and `isolation` are its type's, a plugin's file's too. This amends ADR 0066, which ignored them; `background`, `permissionMode`, `skills`, `hooks`, `mcpServers` and `color` of a file stay ignored. An isolation other than `worktree` and `remote` in a file is none. A Model of another Provider needs the consent it needed before (ADR 0010, ADR 0075).

**The effort on the wire.** A chosen level goes out on every Provider that sends levels, where the Model has it; otherwise the level in force does. Each adapter tells which level a request carries (`Provider::effort_sent`, ADR 0097) by the rule it sends by, and one function, `Outgoing::agent_route`, decides a sub-agent's Model and level both for its requests and for whoever tells of it, so what is told and what is sent cannot differ.

**A sub-agent keeps what it started on.** The Model and the level it starts on, or that it has none, stay its own for its whole run and for the runs a message resumes, whatever the Session changes to. They are settled when it is first told of, at its launch, so its row and its metadata say what its first request carries, although the Session can change while its worktree is made. A level that no request can ask for by name, as the last resort of a Claude subscription (ADR 0034) where the settings list levels without it, is carried all the same. A message that resumes it sends it back to the Provider it ran on ([ADR 0100](0100-let-a-person-send-sub-agents-to-another-provider.md)). In the Combo it started in, it goes to the target that answers: on another Provider, whose Models are others, it takes the Model and the level of the Turn that resumes it, and its metadata says so from the end of that run on; back on the first Provider it goes on as it was there. A workflow's agent keeps both from its start on, when its metadata is written (ADR 0097).

**The metadata.** `agent-<id>.meta.json` holds:

| Member | Value |
|---|---|
| `model` | The Model as the call named it, while the requests go to that Model or to one of that family, else the Model ID they name (`subagent-scope-print.json`; the same as for a workflow's agent) |
| `resolvedModel` | The Model ID the requests name, while `model` is the call's word for it and not that ID; the views name this one |
| `modelNotNamed` | `true` when `model` is not the call's word: it named no Model, or a family that the Provider has no Model of (ADR 0099) |
| `effort` | The level the requests carry; left out when they carry none |
| `launchedWithDefaults` | `true` for a background sub-agent for which nothing chose a Model, an effort or an isolation |
| `worktreePath` | The folder of its own worktree while it has one |
| `pickedEffortModel` | The Session's Model, as recorded |

The reference writes `effort` only when the call named one (`subagent-scope-print.json` has it, `subagent-error-print.json`, whose requests carried `medium`, has not). Ryuzi writes it always, because the level in force changes with the Session's settings and is told nowhere else. Nor does it write `resolvedModel`, which it has in the record of an Agent call's result: a family's word alone does not say which Model ran, since the family's newest changes (ADR 0099). A record of before that member shows what it has. An Agent tool's sub-agent and a workflow's agent are told by one rule (`tell_model`). That `launchedWithDefaults` goes when something was chosen is read from its name; the recordings have only launches with nothing chosen, which carry it in the background and not in the foreground.

**In the shell's rows.** The agents' rows in `/tasks` and the detail of one name the effort after the Model, `Opus 5.5 · medium effort`.

**Print mode keeps its sub-agents.** With a persistent Session, print mode writes each Agent tool's sub-agent, foreground or background, to `subagents/agent-<id>.jsonl` and `.meta.json` beside the Session's transcript, as the shell does and as recorded (`subagent-error-print.json`, entriesAfterExit).

**Agent files while the shell runs.** Each prompt reads the user's and the project's agent files again, through the function the launch reads them with. The project's folders are those of the Workspace as it was trusted at the launch, found once: a repository that appears above it later adds none, where a restart would ask whether to trust it. What appears in those folders is read. The Agent tool's list of types, its calls, a workflow's agent types and the `@` list take the change up. Sub-agents that run keep their types. A file whose agent is named `fork` takes the place of the shell's fork type while it is there, as one does that is there at the launch. A plugin's agents and `--agents` definitions stay as launched.

**A stopped sub-agent's worktree.** Making one may fetch origin's default branch, for up to ten minutes the first time. Stopping the sub-agent, or its workflow's run, ends the fetch, and nothing is made then, so that leaving the shell does not wait for an origin that never answers.

One that wrote in its worktree before it was stopped leaves the worktree there, which the reference tells nobody. Ryuzi names it:

- to the Model, in what tells it of the stop anyway: the result of the TaskStop call, with the members `worktreePath` and `worktreeBranch`; the rejected result of a foreground call, or the interrupted one of a call whose sub-agent the person stopped alone, with the lines a completed one has; the refusal of a message to a sub-agent the person stopped; the notification of a stop with `x` or with Esc in the sub-agent's view, with the element a completed one's has; and, with that element too, what a background Session is told of the sub-agents that ended with the shell that handed it over ([ADR 0089](0089-run-background-sessions-under-one-transient-service-per-profile.md)). Which worktrees are kept is known only once the run has ended, git's removal of an unchanged one included. The person's stop is never held up by that. A call that waited for the sub-agent is answered at once, with what is known then, whether the person stopped the sub-agent alone or with the Turn; that answer tells of the stop, so no notice follows it. The notice of the stop of a background one goes out between Turns, up to 10 seconds after it, and holds nothing up. A hand-over waits up to 3 seconds, and the result of a TaskStop call up to 10, as a message to a stopped sub-agent does. What tells of the stop before the run has ended says of the worktree, in the same sentence, that it is kept only if it holds changes; one that went with the run is not named. Ctrl+C and the stop chord send the Model nothing of their own, and a Turn the person stopped gets no result that could name one;
- to the person, in a row of its own under the stop, once the run has ended;
- in the sub-agent's `/tasks` view, which also says while it runs that it works in a worktree, and where. The list keeps a stopped sub-agent whose worktree was kept, under `Stopped`.

**A failed sub-agent's worktree.** Its notification, or the result of its call where it ran within it, names the worktree and the branch kept for it, as a completed one's does (`subagent-worktree-print.json`, bg-write and fg-write). The notification of a failed one is recorded so (`agent-shell-offer-120x40.json`, worktree-failed); the recordings have no failed one that ran within its call.

## Options not chosen

- Write only the effort that was asked for, as the reference does. It leaves the question the finding asked open: whether an effort was applied.
- Watch the agent folders, as the skills are. Reading a few small files at a prompt needs no thread and no cache that can be stale.
- Let a resumed sub-agent follow the Session. Its metadata would then tell a Model and a level that only its first run had.

## Consequences

An agent file with a `model` that cannot be resolved, or that names another Provider's Model, now refuses the call of its type, as such a definition does. In an untrusted Workspace a project agent file can now choose among the Models of the Session's Provider, the effort and a worktree for its sub-agent; it could already choose the instructions, and it still widens no permission.

A row recorded for `/tasks` differs from Ryuzi's by the effort where a request carries one.

## Evidence

- Recordings: `tests/fixtures/background/subagent-model-print.json`, `tests/fixtures/background/subagent-scope-print.json`, `tests/fixtures/background/subagent-error-print.json`, `tests/fixtures/background/subagent-worktree-print.json`, `tests/fixtures/background/subagent-tasks-120x40.json`.
- Requests and metadata: `apps/cli/tests/terminal_agent_choices.rs`, `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`, `print_mode_keeps_what_a_sub_agent_ran_on` in `apps/cli/tests/tool_loop/agent_model.rs`, and, for each adapter, `a_sub_agents_request_carries_the_level_it_asks_for` (ADR 0097).
- What a sub-agent keeps: `a_sub_agent_keeps_the_model_and_effort_it_started_on` and `a_sub_agents_requests_carry_the_level_told_as_it_starts` in `crates/ryuzi-engine/src/application/chat/tests.rs`, and `an_agent_runs_at_the_effort_told_when_it_started` in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`.
- Another Provider, and a family it lacks: `a_resumed_agents_metadata_names_what_it_went_on_with` in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`, and `the_metadata_names_the_model_that_ran_for_a_family_the_provider_lacks` in `apps/cli/tests/tool_loop/agent_model.rs`.
- The last resort: `a_sub_agent_keeps_the_last_resort_it_was_told` in `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs`.
- The trusted folders: `a_repository_that_appears_above_the_trusted_folder_adds_no_agent` in `apps/cli/tests/terminal_agent_choices.rs`.
- A failed foreground one's worktree: `a_failed_foreground_agent_names_the_worktree_it_left` and `a_foreground_agent_cut_at_the_output_limit_names_the_worktree_it_left` in `apps/cli/tests/print/subagent_worktree/lifetime.rs`.
- A stopped one's worktree: `a_stopped_background_agent_names_the_worktree_it_left` and `a_stopped_foreground_agent_names_the_worktree_it_left` in `apps/cli/tests/print/subagent_worktree/lifetime.rs`, `a_stopped_agents_worktree_is_named` in `apps/cli/tests/terminal_agent_choices.rs`, `what_tells_of_a_stop_names_the_worktree_the_agent_left`, `a_row_names_the_worktree_of_an_agent_the_person_stopped` and `the_row_of_a_left_worktree_stands_under_the_stop` in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`.
- A person's stop that waits for no run: `a_stop_waits_for_no_run_of_an_agent_its_call_waits_for` in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`.
- A worktree told of before the run has ended: the same `what_tells_of_a_stop_names_the_worktree_the_agent_left`, `a_worktree_whose_run_goes_on_is_told_of_as_one_that_may_go` in `crates/ryuzi-engine/src/application/tools/agent.rs`, and `the_answer_to_a_stop_says_of_a_worktree_that_may_go_that_it_may` in `crates/ryuzi-engine/src/application/tools/shell_control.rs`.
- A file named `fork`: `a_file_named_fork_takes_the_fork_types_place_while_it_is_there` in `crates/ryuzi-engine/src/application/tools/agent.rs`.
- A stop while a worktree is made: `the_shell_is_left_while_a_worktree_waits_for_an_origin_that_never_answers` in `apps/cli/tests/terminal_agent_choices.rs`, `a_stopped_agents_first_fetch_is_ended_and_no_worktree_is_made` in `crates/ryuzi-engine/src/adapters/output/git/worktree.rs`, and `stopping_the_run_ends_the_making_of_a_worktree` in `crates/ryuzi-engine/src/application/tools/workflow/agents/tests/isolation.rs`.
- Not recorded: isolation in the reference's shell, and an agent file's `model`, `effort` and `isolation` there.
