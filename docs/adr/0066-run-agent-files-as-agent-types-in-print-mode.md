# 0066. Run agent files as Agent types in print mode and only let them narrow the offer

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: parity (agent's call)
- Deviates from reference: yes: the heading, the `general-purpose` line and the frame after an agent file's body are Ryuzi's own prose, a call with `run_in_background` true is refused, and the shell offers no Agent tool
- Spec: f12/R13
- Amends: none
- Amended by: none
- Superseded by: none

## Context

None recorded.

## Decision

Print mode reads the user's agent files from the profile's `agents` folder and the project's from `.ryuzi/agents` in the Workspace and above it to the repository root, and offers each as an Agent type to the Agent tool. A project agent hides a user agent of the same name; the types are listed in the order of their names ignoring case, with `general-purpose` among them unless a file agent has that name and replaces it. Each type is listed with its name, description and tools. The heading, the `general-purpose` line and the frame after an agent file's body are Ryuzi's own prose (`HEADING`, `GENERAL_LINE` and `FRAME` in `src/application/tools/agent.rs`), and the comparator's wording holds for the refusals and the other list text. A file's body is given to its sub-agent as the instruction text with `FRAME` after a blank line; the built-in type gets `INSTRUCTIONS`.

Project agent files count in an untrusted Workspace, as in the comparator: they are read as data and no command from them runs, so this falls outside ADR 0052's rule for project hooks and servers. The Session's own permission rules judge every tool call of the sub-agent. `tools` and `disallowedTools` narrow the tools offered to the sub-agent: declared tools are resolved against the child's inventory in declared order, once each, with rule content ignored for the match; a `mcp__` entry, an unknown name and `Agent` resolve to nothing. An empty declared list is listed as `All tools` but offers nothing. A list that is not well formed is a declared list of the entries that could be read and never "every tool" (decided here, not measured), and when the offer ends empty the launch of the sub-agent is refused with the zero-tools refusal. The members `model`, `effort`, `isolation`, `background`, `permissionMode`, `skills`, `hooks`, `mcpServers` and `color` are ignored, and the file still runs; `disallowedTools` is not one of them. A call with `run_in_background` true is refused, a call without `subagent_type` uses `general-purpose`, and the shell offers no Agent tool.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: fixtures `background/subagent-custom-print.json`, `background/subagent-offer-print.json` and `background/subagent-tools-print.json`; offline tests in `tests/tool_loop/agent.rs` (`file_exclusions`, `malformed_star`, `malformed_empty`, `custom_type`, `undeclared_tools_give_the_usual_offer`, `tools_that_resolve_to_nothing`, `empty_tools_offer_nothing`, `general_purpose_file_replaces_the_built_in_type`, `plugin_agents_are_no_types`, `unknown_type`, `background`) and the unit tests in `src/application/tools/agent.rs`, `src/domain/agent.rs` and `src/adapters/output/agents.rs`; the comparator measurement `file-disallowed`. Not measured: the ambiguity refusal text (read from the comparator's code with names in table order), dash forms outside `-` and U+2010 to U+2015, a duplicate entry, and the open points in the compatibility register.
