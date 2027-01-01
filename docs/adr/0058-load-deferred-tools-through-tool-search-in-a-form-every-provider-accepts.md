# 0058. Load deferred tools through ToolSearch in a form every Provider accepts

- Status: accepted
- Date: 2026-12-14 (date of the first commit)
- Decided by: the owner
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: a deferred tool is loaded as a text result and an ordinary definition, in a form every Provider accepts
- Spec: f08/R22; f12/R7
- Amends: 0056
- Amended by: none
- Superseded by: none

## Context

[ADR 0056](0056-offer-deferred-tools-directly-until-tool-search-exists.md) sent the NotebookEdit, WebFetch and WebSearch schemas with the other tools until ToolSearch existed. The ticket that discovers deferred tools with ToolSearch delivers ToolSearch, so the three are deferred again: a request names them in one announcement and carries a definition only after a search matched it. This replaces ADR 0056, except its last paragraph: every tool a Model may call still needs a check that a request from a real launch path offers it or announces it.

## Decision

The comparator's form depends on its Provider. A hit is a result of `tool_reference` blocks, the next request declares the matched tools with `defer_loading`, and the request names a tool-search beta ([select](../../tests/fixtures/context/tool-search-select-print.json), [persistence](../../tests/fixtures/context/tool-search-persistence-120x40.json)). The owner decided on 2026-12-14 that Ryuzi does not send that form. A hit is a text result: a `<functions>` block with one `<function>` line per matched tool, holding its name, description and parameters. From the next request on, each matched tool is an ordinary definition in the tool list. No Provider adapter changes, and every Model gets the same requests.

This is a deliberate difference from the comparator. The text form is the one its bundle holds for a Model without reference support; it was read there and no run produced it.

What stays compared with the comparator:

- the announcement and its place, once for a Session and again after compaction, then also naming the tools loaded earlier ([persistence](../../tests/fixtures/context/tool-search-persistence-120x40.json));
- the query language, the ranking, the text of a miss and the input errors, in the 14 measured cases ([queries](../../tests/fixtures/context/tool-search-queries-print.json)) and 44 further inputs ([inputs](../../tests/fixtures/context/tool-search-inputs-print.json)), each compared as far as Ryuzi's own tools go: the comparator's runs also held tools Ryuzi does not have;
- a loaded tool staying loaded in later Turns and in a reopened Session;
- the question an ask rule on ToolSearch opens ([interactive](../../tests/fixtures/context/tool-search-120x40.json));
- the switches: a deny rule on ToolSearch, `--disallowedTools ToolSearch`, or `ENABLE_TOOL_SEARCH=false`, sends the deferred tools in full with no announcement, and every enabled tool server's tools after the built-in tools, grouped by server in configuration order ([switches](../../tests/fixtures/context/tool-search-switches-print.json)). A request to a Model that has no tool search carries the same list, whatever the switches say; the Model is told from its name.

A tool that is already offered is found by its exact name or by `select:` and returned as a definition, as measured; the request's tool list does not change. A search loads definitions and grants nothing. A call of a loaded tool passes the checks it passed before, and a tool that a deny rule or a setting disables is neither announced nor found. A reopened Session restores loaded names only from the results of its own ToolSearch calls that ran, and only the names of deferred built-in tools.

Not measured: `/clear` drops the loaded definitions, as a new Session holds none.

**Amended 2026-12-17 (TaskStop).** TaskStop is a new tool and joins the deferred tools: it is named in the announcement and loaded through ToolSearch in the text form above; where ToolSearch is off, or the Model has no tool search, it is offered in full with the other deferred tools; a deny rule naming it takes it out of the announcement and the offer. `select:KillShell` finds it. Its name and input schema are the comparator's (`task_id`, and `shell_id` as its deprecated spelling, neither required); its description text is Ryuzi's own, as the recording holds only its length. It stops only a background command the Session's main conversation started with Bash and still holds, named by the identifier the Bash result gave, through the same stop as the background panel; a sub-agent's command is not reached, and a sub-agent's call reaches none. Its answers, permission rule and records are in the ticket that runs and interrupts an owned process, comment of 2026-12-17.

**Amended 2027-01-01 (TaskStop from a sub-agent).** The sentence "a sub-agent's command is not reached, and a sub-agent's call reaches none" still holds for the main conversation's TaskStop of a sub-agent's command, and no longer for a sub-agent's own call. A sub-agent's TaskStop reaches the background commands, the Monitors and the sub-agents that it started itself, at any depth below it, and nothing else: an ID of the main conversation's work or of another sub-agent is answered as an unknown task. The reference does so since 2.1.349 ("Fixed subagents being unable to stop the background agents they started"). Until f12-background-and-delegated-work/104 lands, a sub-agent's call reaches none.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: `tests/fixtures/background/bk-stop-print.json` and the other stop recordings, replayed by the `task_stop` tests and `tool_search_disabled` in `apps/cli/tests/tool_loop.rs`; `kill_shell_selects_task_stop` in `crates/ryuzi-engine/src/application/tools/tool_search.rs`.
