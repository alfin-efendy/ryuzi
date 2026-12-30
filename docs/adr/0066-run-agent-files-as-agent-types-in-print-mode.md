# 0066. Run agent files as Agent types in print mode and only let them narrow the offer

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: parity (agent's call)
- Deviates from reference: yes: the heading, the `general-purpose` line and the frame after an agent file's body are Ryuzi's own prose, a call with `run_in_background` true is refused, and the shell offers no Agent tool (neither holds since ADR 0072 and ADR 0091), and the built-in types `claude` and `claude-code-guide` are not offered
- Spec: f12/R10; f12/R13
- Amends: none
- Amended by: 0072, 0091, 0094, 0096
- Superseded by: none

## Context

None recorded.

## Decision

Print mode reads the user's agent files from the profile's `agents` folder and the project's from `.ryuzi/agents` in the Workspace and above it to the repository root, and offers each as an Agent type to the Agent tool. A project agent hides a user agent of the same name; the types are listed in the order of their names ignoring case, with `general-purpose` among them unless a file agent has that name and replaces it. Each type is listed with its name, description and tools. The heading, the `general-purpose` line and the frame after an agent file's body are Ryuzi's own prose (`HEADING`, `GENERAL_LINE` and `FRAME` in `crates/ryuzi-engine/src/application/tools/agent.rs`), and the comparator's wording holds for the refusals and the other list text. A file's body is given to its sub-agent as the instruction text with `FRAME` after a blank line; the built-in type gets `INSTRUCTIONS`.

Project agent files count in an untrusted Workspace, as in the comparator: they are read as data and no command from them runs, so this falls outside ADR 0052's rule for project hooks and servers. The Session's own permission rules judge every tool call of the sub-agent. `tools` and `disallowedTools` narrow the tools offered to the sub-agent: declared tools are resolved against the child's inventory in declared order, once each, with rule content ignored for the match; a `mcp__` entry, an unknown name and `Agent` resolve to nothing. An empty declared list is listed as `All tools` but offers nothing. A list that is not well formed is a declared list of the entries that could be read and never "every tool" (decided here, not measured), and when the offer ends empty the launch of the sub-agent is refused with the zero-tools refusal. The members `model`, `effort`, `isolation`, `background`, `permissionMode`, `skills`, `hooks`, `mcpServers` and `color` are ignored, and the file still runs; `disallowedTools` is not one of them. A call with `run_in_background` true is refused, a call without `subagent_type` uses `general-purpose`, and the shell offers no Agent tool.

**Amended 2026-12-17 — corrections to narrowing a sub-agent's tools.** A `disallowedTools` value that cannot be read is not ignored: the agent is still listed with `Tools: None`, and its sub-agent is refused before it starts with the zero-tools refusal, as for an unreadable `tools` list (`Tools::Invalid`; decided here, not measured); entries readable from a partly readable list stay withheld. Blanks around a tool name are trimmed in both lists, before any rule content and for a name without `(`: `"Read "` declares `Read`, which narrows, and `" Bash "` excludes `Bash`. A sub-agent keeps its parent's limits, exclusions and configured hooks: the file's exclusions are added to the ones the parent already held (never replacing them), a declared list is resolved through the inventory the parent's limits leave, and a tool the file withholds runs no PreToolUse or PostToolUse hook and gets the not-offered text (`file_exclusion_skips_hooks`); the file's `hooks` member stays ignored. The entries of `disallowedTools` stay exact tool names: a star there is no pattern (not measured).

**Amended 2026-12-21 — the shell's Agent offer (ADR 0091).** The sentence above that the shell offers no Agent tool no longer holds: the shell offers the Agent tool (`agent::SHELL` in `crates/ryuzi-engine/src/application/tools/agent.rs`), and every call of it launches a background sub-agent, which the engine's launcher (`crates/ryuzi-engine/src/application/driver/launcher.rs`, ticket f12-background-and-delegated-work/38) runs once the Turn has ended. What this record decides about agent files and narrowing applies to it unchanged. Print mode's background sub-agents run from their calls on (ADR 0091), and since 2026-12-22 the shell's do too (ADR 0091's note of that date).

**Amended 2026-12-22 — a type left without a tool (ADR 0094).** The sentences above that refuse a sub-agent whose offer ends empty hold no longer where `disallowedTools` names, without rule content, the tool of every entry of the `tools` list, or where the type has no `tools` list: that sub-agent runs without tools. An unreadable `tools` or `disallowedTools` value refuses as before.

**Amended 2026-12-25 — the shell's Agent offer follows print mode's (ticket f12-background-and-delegated-work/78).** The sentence above that names `agent::SHELL` no longer holds: the shell offers the Agent tool of print mode, with the `fork` type and `isolation` (`SPEC` and its variants in the same file). While `RYUZI_FORK_SUBAGENT` is unset or true it has no `run_in_background`, and every call launches a background sub-agent; with the variable false it has `run_in_background` and no `fork`, and a call that sets it false waits for its sub-agent. Beside a deny rule for `Agent(fork)` the description leaves `fork` out. Evidence: `tests/fixtures/background/agent-shell-offer-120x40.json`.

**Amended 2026-12-26 — a file's Model, effort and isolation (ADR 0096).** The sentence above that ignores a file's members no longer holds for `model`, `effort` and `isolation`: they are its type's, as a `--agents` definition's are. The other members it names stay ignored.

**Amended 2026-12-28 — what a sub-agent has (the orchestrator's ruling under the owner's delegation).** The recording `tests/fixtures/background/agent-mcp-servers-print.json` wins over three rules of this record. First, what a definition's `tools` or `disallowedTools` leaves a conversation is that conversation's alone: a sub-agent it starts has the Session's whole set, Ryuzi's own tools as well as the servers', whether `--agent` narrowed the main conversation (`session-main-listed`) or a type narrowed the sub-agent that starts it (`session-nested-disallowed`). This replaces the note of 2026-12-17 where it hands down a parent's limits and exclusions. The person's deny rules and `--disallowedTools` are no definition's list and hold for every sub-agent, and so do the spawn depth limit and the hooks. Second, an entry of a `tools` list gives a server's tools: `mcp__<server>__<tool>` that tool, `mcp__<server>` or `mcp__<server>__*` all of that server, in the place of the entry (`session-listed`, `session-listed-server`, `session-listed-star`). This replaces the sentence that a `mcp__` entry resolves to nothing. An entry only offers a tool; whether a call runs is still for the rules. Third, an entry of `disallowedTools` that names a server or its star takes all tools of that server (`session-disallowed`, `session-disallowed-star`), and one that starts with `mcp__` is read as a deny rule is (ADR 0064). This replaces the sentence that a star there is no pattern, for those entries; the entries for Ryuzi's own tools stay exact names.

**Note 2026-12-29 — the built-in types `claude` and `claude-code-guide` (the orchestrator's ruling under the owner's delegation).** The recorded lists hold two built-in types that Ryuzi does not offer: `claude` in print mode and in the shell (`tests/fixtures/background/subagent-types-print.json`, `tests/fixtures/background/subagent-types-shell-120x40.json`) and `claude-code-guide` in the shell. Both describe another product: its name, its documentation and its hosted services. A call that names one gets the refusal of an unknown type, unless an agent file or a definition has that name. The other built-in types stay as recorded.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: fixtures `background/subagent-custom-print.json`, `background/subagent-offer-print.json` and `background/subagent-tools-print.json`; offline tests in `apps/cli/tests/tool_loop/agent.rs` (`file_exclusions`, `malformed_star`, `malformed_empty`, `custom_type`, `undeclared_tools_give_the_usual_offer`, `tools_that_resolve_to_nothing`, `empty_tools_offer_nothing`, `general_purpose_file_replaces_the_built_in_type`, `plugin_agents_are_no_types`, `unknown_type`, `background`, `unreadable_exclusions`, `padded_tool_names`, `file_exclusion_skips_hooks`, `parent_ask`) and the unit tests in `crates/ryuzi-engine/src/application/tools/agent.rs` (`restrict_keeps_parent_limits`), `crates/ryuzi-engine/src/domain/agent.rs` and `crates/ryuzi-engine/src/adapters/output/agents.rs`; the comparator measurement `file-disallowed`. Not measured: the ambiguity refusal text (read from the comparator's code with names in table order), dash forms outside `-` and U+2010 to U+2015, a duplicate entry, and the open points in the compatibility register.
