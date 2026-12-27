# 0099. Name the newest Model of a sub-agent's Model family

- Status: accepted
- Date: 2026-12-27
- Decided by: the owner for the rule (a family means its newest Model); the values are Anthropic's public documentation, read on 2026-12-27
- Kind: deliberate difference from the pinned reference; parity with the reference as it is documented now
- Deviates from reference: yes: `sonnet` and `opus` name the 5.6 Models, where the pinned reference sends the 5.5 ones; Opus 5.6 and Sonnet 5.6 are known Models, where it treats their IDs as unrecognized
- Spec: f12-background-and-delegated-work/R12
- Amends: 0001
- Amended by: none
- Superseded by: none

## Context

The Agent tool and a workflow's `agent()` name a Model by family. The table behind the families (ADR 0001, amendment of 2026-12-23) is the one of Claude Code 2.1.337, and `tests/fixtures/background/subagent-model-print.json` records it: `sonnet` goes out as `claude-sonnet-5-5` and `opus` as `claude-opus-5-5`. Anthropic released Claude Opus 5.6 and Claude Sonnet 5.6 on 2026-12-21, after that version.

Ryuzi treated a 5.6 ID as an unknown version: 32,000 output tokens, `high` where nothing chose an effort, no system message among the others for Sonnet, and its ID in place of a name.

## Decision

**The families.** Each family names its newest Model on Anthropic's API:

| Family | Model ID | Source |
|---|---|---|
| `sonnet` | `claude-sonnet-5-6` | [Models overview][models], "Latest models"; [Claude Code, model configuration][cc-models], the aliases on the Anthropic API |
| `opus` | `claude-opus-5-6` | the same |
| `haiku` | `claude-haiku-5-5`, as before | the same: no newer Haiku |
| `fable` | `claude-fable-5-2`, as before | the same: no newer Fable |

The rest of the rule stays (ADR 0001): a family the conversation's own Model belongs to means that Model, which the reference still documents ([Claude Code, sub-agents][cc-agents], "Same family"); a Provider with a catalog gives the table's Model where it lists it, else the newest it lists; with none, the sub-agent keeps the conversation's Model. `--model` and `/model` send an alias unchanged. The table stands in one place, `FAMILIES` in `crates/ryuzi-engine/src/domain/model.rs`.

**The two Models.** What Ryuzi knows of Opus 5.6 and Sonnet 5.6:

| What | Value | Source |
|---|---|---|
| Output limit | 128,000 tokens | [Models overview][models], "Max output"; [Thinking configuration][thinking], "Output limit" |
| Context window | 1,000,000 tokens; Ryuzi gave it already | [Models overview][models] |
| Thinking | always adaptive; `disabled`, `enabled` and `between_tools` are refused with a 400. A subscription's request asks for `adaptive` at once, one with a key once the Model refused `disabled` in words that name `adaptive`, as for 5.5; Ryuzi did both already | [Thinking configuration][thinking], "Thinking types by model"; the words: the migration guides of [Opus 5.6][opus-migration] and [Sonnet 5.6][sonnet-migration] |
| Effort levels | `low`, `medium`, `high`, `xhigh`, `max`; Ryuzi gave them already | [Effort][effort] |
| Effort where nothing chooses one | `medium` | [Effort][effort]; [Claude Code, model configuration][cc-models] |
| System messages among the others | taken by both; Ryuzi folded them into the user's message for Sonnet 5.6 | [Mid-conversation system messages][system], "Availability" |
| Names in `/tasks` and `/workflows` | `Opus 5.6`, `Sonnet 5.6` | [Models overview][models] |

**What has no source.** It stays as for an unknown version:

- The `anthropic-beta` value `per-turn-control-2026-07-01`, which a subscription's requests carry for Opus 5.5 and Fable 5.1. The API's documentation does not say which Models take it, and Ryuzi uses nothing it switches on.
- The scale of 400,000 tokens that `/context` draws for Opus 5.5, which is measured on that Model alone.

**What the metadata names.** The metadata of a sub-agent, of the Agent tool or of a workflow, tells the family its call named only while its requests go to a Model of that family, with that Model's ID beside it as `resolvedModel` (ADR 0096). A family the Provider has no Model of, and a run a message resumed on another Provider, are told with the Model ID that was sent, marked `modelNotNamed`.

## Options not chosen

- **The newest member of a catalog before the table's Model.** A catalog can list variants of one Model (`-thinking`, `-fast`) that a family does not mean. The table is raised instead.
- **Every later version as the last one known.** Sonnet 5.6 refuses the thinking type that Sonnet 5.5 asks for: a version says nothing of the next one.
- **The `ultracode` setting on the 5.6 Models.** Claude Code documents it for every Model with `xhigh`. It is a setting of the Session's Model, not of a family, and stays with R70.

## Consequences

- A new Model of a family needs a change of the table, after the adapters know the Model.
- The recorded cases of `sonnet` are compared with Sonnet 5.6 in the place of Sonnet 5.5 (`family_model` in `apps/cli/tests/common/mod.rs`).
- On Opus 5.6 and Sonnet 5.6, as on Fable 5.2, the API refuses by default a request that sends a thinking block back after the system prompt, the tools or an earlier message changed ([Prefix checks on thinking blocks][prefix]). Ryuzi neither sends the beta header that turns the refusal off nor answers one. Three of its requests make or made such a change:
  - **A tool that ToolSearch loaded** joins the request's `tools`. In a Session of the owner's of 2026-12-26 on `claude-opus-5-6` with a Claude subscription, ToolSearch loaded a tool twice, after 152 and after 211 thinking blocks; thinking was sent back afterwards, and no request was refused. So this is no known fault, whatever the documentation says. That Session does not show how a request with an API key fares, nor one on Sonnet 5.6.
  - **The follow-up's text after a tool round** (ADR 0039) was gone from the request after it, which sent back the thinking that came after that text. It stays in the history now, behind the results it was sent with, so that the next request starts with what the last one sent, also in a resumed Session. No transcript shows it.
  - **The follow-up's text after a blank first reply** to a prompt still is in one request only: the next one starts with the prompt alone and sends back the thinking that came after that text. No refusal of it was seen.
- Opus 5.6 needs an account with 30-day data retention or an exception from it ([What's new in Opus 5.6][opus-new]). Without either, the API refuses the requests of an agent whose call names `opus` in a Session on another family's Model; the full Model ID in an agent type or in `RYUZI_SUBAGENT_MODEL` names an older Opus.

## Evidence

- Recording: `tests/fixtures/background/subagent-model-print.json` (summary; x-c-haiku, x-c-fable, x-bg-c), which this decision departs from for `sonnet` and `opus`. No recording has a 5.6 Model that the reference knows.
- The families: `a_family_names_its_newest_model_on_a_provider_that_takes_any_id` in `crates/ryuzi-engine/src/domain/model.rs`; `a_background_call_naming_a_family_sends_its_newest_model_id` and `a_sub_agent_runs_on_the_model_the_recorded_order_gives` in `apps/cli/tests/tool_loop/agent_model.rs`; `a_background_sub_agents_family_goes_out_as_its_newest_model_id` in `apps/cli/tests/terminal_agent_commands.rs`.
- The Models: `the_5_6_models_are_asked_as_they_are_documented` and the output limits `opus_5_6` and `sonnet_5_6` in `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs`; `effort_default_of_an_anthropic_model_follows_the_comparator_rule` in `crates/ryuzi-engine/src/adapters/output/catalog.rs`.
- The follow-up's text: `the_follow_ups_text_stays_before_the_thinking_it_led_to` in `apps/cli/tests/tool_loop/agent.rs`; `a_follow_up_after_a_tool_round_stays_in_the_history_and_out_of_the_transcript` in `apps/cli/src/adapters/input/tui/tests/unfinished_reply.rs`; `a_follow_up_joins_the_results_before_a_system_message` in `crates/ryuzi-engine/src/domain/journal.rs`.
- The metadata: `the_metadata_names_the_model_that_ran_for_a_family_the_provider_lacks` in `apps/cli/tests/tool_loop/agent_model.rs`; `a_resumed_agents_metadata_names_what_it_went_on_with` in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`.

[models]: https://platform.claude.com/docs/en/about-claude/models/overview
[thinking]: https://platform.claude.com/docs/en/build-with-claude/thinking/reference/configuration
[effort]: https://platform.claude.com/docs/en/build-with-claude/effort
[system]: https://platform.claude.com/docs/en/build-with-claude/mid-conversation-system-messages
[prefix]: https://platform.claude.com/docs/en/build-with-claude/preserved-thinking/prefix-checks
[opus-new]: https://platform.claude.com/docs/en/models/opus-5-6/whats-new-opus-5-6
[opus-migration]: https://platform.claude.com/docs/en/models/opus-5-6/migration-guide
[sonnet-migration]: https://platform.claude.com/docs/en/models/sonnet-5-6/migration-guide
[cc-models]: https://code.claude.com/docs/en/model-config
[cc-agents]: https://code.claude.com/docs/en/sub-agents
