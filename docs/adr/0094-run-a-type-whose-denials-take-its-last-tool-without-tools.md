# 0094. Run a type whose denials take its last tool without any tool

- Status: accepted
- Date: 2026-12-22
- Decided by: the orchestrator of the f12-background-and-delegated-work run, by the owner's rule that a recording wins (2026-12-14) and the rewrite stays 1:1
- Kind: parity (agent's call)
- Deviates from reference: yes: a `disallowedTools` value that cannot be read still refuses, and a server-wide `mcp__` entry there does not count as taking a listed tool of that server (until the amendment of 2026-12-28; since then it does)
- Spec: f12-background-and-delegated-work/R66
- Amends: 0066
- Amended by: none
- Superseded by: none

## Context

ADR 0066 refuses the launch of a sub-agent with the zero-tools refusal whenever narrowing leaves its offer empty, a type whose own `disallowedTools` take each of its tools included. That was decided there, not measured. The recording made for ticket 49 shows the comparator run such a type without tools, for a workflow's agent and for the Agent tool alike: its request offers no tool, and its answer is handed back as any other (`workflow-agent-types-print.json`: `tools-left` and `left-workflow`, and `agentLeftCases` `bare` and `left-agent`). The same cases show what still refuses: a `tools` list with an entry that resolves to nothing and that no denial takes, and the refusal names those entries alone. The comparator's source agrees: it refuses only when it has such an entry to name, and never for a type without a `tools` list (chunk-4zpg8dzx.js `sW` and the launch that calls it). There a denial with rule content, such as `Read(src/**)`, takes the whole tool from the sub-agent but does not answer for the list's entry: the entry is one the sub-agent may not have, and the launch is refused (`WBt`, the set of bare denials; not recorded). For a workflow's agent the call's `disallowedTools` join the type's before the list is judged (chunk-dy1shxyf.js).

## Decision

This record amends ADR 0066 on when a sub-agent that would have no tool is refused; the rest of ADR 0066 stands.

**Without a `tools` list.** A type without one, or with `*`, is never refused for being left without tools, whether its own `disallowedTools`, the call's or the Session's limits leave none. Its sub-agent runs without tools.

**With a `tools` list.** The launch is refused when the offer ends empty and an entry of the list remains whose tool `disallowedTools` does not name without rule content. The refusal names the remaining entries only; one whose tool a denial with rule content took is named as not available to sub-agents. When `disallowedTools` names the tool of every entry without rule content, the sub-agent runs without tools. For a workflow's agent, the call's `disallowedTools` count with the type's own.

**Unreadable values.** An unreadable `tools` or `disallowedTools` value keeps the refusal ADR 0066 gives it. No recording shows either.

The rule holds for the Agent tool, in the shell as in print mode, and for a workflow script's `agent()`.

**Amended 2026-12-28 — a whole server in either list (the orchestrator's ruling under the owner's delegation).** A `tools` list now gives a server's tools (ADR 0066, the note of this date; `tests/fixtures/background/agent-mcp-servers-print.json`, `session-listed`, `session-listed-server` and `session-listed-star`), so the clause that a server-wide `mcp__` entry in `disallowedTools` does not count as taking a listed tool of that server no longer holds. `mcp__<server>`, `mcp__<server>__*` and the forms for every server answer for each entry that names that server or a tool of it, and a type whose list they empty runs without tools; a pattern over part of a server's tools answers for none, as in the comparator's source (chunk-4zpg8dzx.js, `WBt`; not recorded). An entry that names a server which gives no tool still refuses the launch when nothing else is left, and the refusal names it as such.

## Options not chosen

Keeping the refusal for a type whose own `disallowedTools` take each of its tools: it is safer to read, but the comparator runs the agent, and a script or a conversation that expects its answer would get an error instead.

## Consequences

A sub-agent can be started with no tool at all. It can read, run and change nothing, so this lets no call through that was refused before. A server-wide entry such as `mcp__peer` in a type's `disallowedTools` does not count as taking a listed `mcp__peer__tool`, so Ryuzi refuses that type where the comparator's source would run it; a sub-agent's `tools` list gives it no server's tool in Ryuzi (ADR 0066).

## Evidence

Evidence: the comparator recording `tests/fixtures/background/workflow-agent-types-print.json` (cases `tools-left` and `left-workflow`, `agentLeftCases`; smoke pin 22c67de30d21ccd5); static reading of chunk-4zpg8dzx.js (`WBt`, `sW`, the launch's zero-tools check) and chunk-dy1shxyf.js (the joined `disallowedTools`); offline tests `exclusions_leave_nothing`, `a_rule_with_content_does_not_answer_for_a_listed_tool` and `a_type_whose_denials_take_every_tool_runs_without_any` in `apps/cli/tests/tool_loop/agent.rs`, and `a_call_or_a_definition_that_takes_a_types_last_tool_runs_its_agent_without_tools`, `a_rule_with_content_that_takes_a_types_last_tool_refuses_the_type` and `a_type_left_without_a_tool_is_refused_only_for_an_entry_its_denials_do_not_take` in `apps/cli/tests/print/workflow_agent_types.rs`.
