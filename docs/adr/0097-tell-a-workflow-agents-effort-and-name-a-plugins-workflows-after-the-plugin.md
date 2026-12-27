# 0097. Tell a workflow agent's effort, and name a plugin's workflows after the plugin

- Status: accepted
- Date: 2026-12-26
- Decided by: the orchestrator for the `effort` member and the plugin's names, in the task that asked for both; the rest is the agent's call
- Kind: deliberate difference for the `effort` member of an agent's metadata; parity for the level a request carries; the reference's plugin workflows are not measured
- Deviates from reference: yes: an agent's `agent-<id>.meta.json` tells the effort its requests carry, which the reference leaves out, also where the call names one
- Spec: f12-background-and-delegated-work/R12; f12-background-and-delegated-work/R66; f12-background-and-delegated-work/R67; f12-background-and-delegated-work/R80
- Amends: none
- Amended by: none
- Superseded by: none

## Context

**Effort.** A script's `agent(prompt, {effort})`, its agent type and `RYUZI_SUBAGENT_EFFORT` choose the level an agent's requests ask for, in the order `workflow-model-print.json` records. On the Anthropic Provider the chosen level went out. The adapters of OpenAI, of a ChatGPT subscription and of OpenCode Go took a level of its own from a short helper's request alone: a sub-agent's was dropped there, without a word, and the Session's went out. On a Claude subscription, a call that asks for no level, as `effort: 3` does, got the fixed `high` that ADR 0034 keeps as a last resort. Nothing an agent left behind showed any of this: its metadata names no effort, and `pickedEffortModel` is the Session's Model, as recorded, also for an agent on another Model.

**Plugins.** The catalog of workflow names had a place for the plugins' (decision D17), and nothing filled it. A plugin's `workflows/build.js` ran by its path alone.

## Decision

**The level a request carries.** Every Provider whose requests name an effort sends the one its sub-agent asks for, where the Model takes that level. Where it does not, the level in force for that Model goes out, as before. A call that gives a number asks for none, and no default or last resort takes its place; a ChatGPT subscription's body always names a level, so there the adapter's own first level goes out, or `none` where the Model lists it.

**The levels of a ChatGPT account's Models.** The shell reads an account's listing when the Model picker opens. Until then the listing last saved for the account says which levels its Models take, for a level a sub-agent or a helper asks for. The level in force is still not taken from it.

**The metadata.** `agent-<id>.meta.json` has the member `effort` after `model` and `modelNotNamed`, where the reference has the member of that name in the metadata of an Agent call that names one (`subagent-scope-print.json`). It is the level the agent's requests carry as it starts, once the call, the type, the variables, the settings, the Session and the Model have been weighed. It is left out where the requests carry none. The adapter that sends the requests answers for it (`Provider::effort_sent`), so the record and the request cannot take different rules. The run's snapshot and `/workflows` tell the same level (ADR 0098). `pickedEffortModel` stays the Session's Model: `workflow-agent-records-print.json` (typed-model) and `workflow-journal-print.json` (keys, k3) record it so.

**A plugin's workflows.** The `.js` files right inside the `workflows` folder of a plugin the launch loaded are read by the rules of the custom files. Each is named `<plugin>:<name>`, `<name>` being the one in its `meta`, as the plugin's commands, skills and agents are named (ADR 0046). Custom definitions go before them and they go before the built-in ones (D17). They ask for the permission a custom workflow asks for, by that name. Each is a command among the plugin's, tagged as a workflow's, unless workflows are off. Which plugins are loaded is decided where it was: by `enabledPlugins`, `--plugin-dir` and the trust rules of ADR 0052.

## Options not chosen

- **Telling the level the call asked for.** The reference does so for the Agent tool. It would hide the case that led here: a level that was asked for and did not go out.
- **Sending an asked level that no listing names.** The Provider would refuse the request of an agent whose Model lacks the level.
- **Reading the plugins again at each Workflow call.** The tool would then follow a plugin turned on or off during the Session, as the shell's commands do at their next reload. A plugin's agents, hooks and servers stay those of the launch, and its workflows do too; their files are read at each call.
- **The manifest's `workflows` member**, which names other files. Ryuzi reads no manifest member that moves a contribution.

## Consequences

- A sub-agent of the Agent tool, a teammate and an observer send their level on the same Providers now.
- The level in force can change while an agent runs, by `/effort`: the agent keeps the Model and the level it started with (ADR 0096), and its metadata tells those.
- Antigravity's requests have no field for an effort, so its agents' metadata names none.
- In the shell, a plugin turned on during a Session has its workflow's command at the next reload of the commands, and the Workflow tool finds the workflow after the next launch.

## Evidence

- Recordings: `tests/fixtures/background/workflow-model-print.json` (the order, and probe 17, a number), `workflow-journal-print.json` (keys: k3 and k4), `workflow-agent-records-print.json` (typed-model), `subagent-scope-print.json` (the Agent tool's `effort`).
- The Model beside the level: `an_agents_metadata_names_a_family_only_where_it_ran` in `crates/ryuzi-engine/src/application/tools/workflow/agents/tests/records.rs` (ADR 0096).
- Requests and metadata, end to end: `apps/cli/tests/print/workflow_effort.rs`, `apps/cli/tests/print/workflow_resume.rs` (`a_call_that_runs_anew_asks_for_its_effort_again`).
- Each adapter: `a_sub_agents_request_carries_the_level_it_asks_for` in `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs`, `openai/provider_tests.rs` and `opencode/go_tests.rs`; `a_codex_sub_agent_asks_for_a_level_of_the_saved_listing_until_one_is_read` and `a_codex_body_names_the_level_that_is_told`.
- Plugins: `apps/cli/tests/print/workflow_plugins.rs`; `a_plugins_workflow_is_listed_reviewed_and_run_by_its_name` in `apps/cli/tests/terminal_workflow.rs`; `a_plugins_workflows_are_found_under_its_name` in `crates/ryuzi-engine/src/adapters/output/workflows.rs`; `a_loaded_plugins_workflows_are_commands_while_workflows_are_on` in `plugins.rs`. No recording covers a plugin's workflow.
