# 0064. Name a whole tool server in a permission rule, by the server a tool belongs to

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: an allow rule is granted by the server the tool belongs to
- Spec: f09/R49
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The reason is that a tool's name alone does not say which server owns it, and an allow must not reach another server's tool: matching by the text of the name for allow too, as before, allowed the tool `b__c` of the server `a` under a rule written for the server `a__b`. Deny and ask keep the comparator's broad reading because broad is the safe side.

## Decision

A tool of a tool server has the full name `mcp__<server>__<tool>`. A rule `mcp__<server>` or `mcp__<server>__*` names the whole server; `mcp__*` and `mcp__*__*` name every server. A bare rule whose name holds `__` is one tool's exact name and never a server; a server whose name holds `__` takes the `__*` form. A server-wide allow covers exactly the tools of the server of that name and never every server.

An allow rule is granted by the server the tool belongs to, not by the text of its name: a tool owned by another server is not allowed under a rule that could also be read as its name, and when two configured servers have the same name after `:` becomes `_`, a server-wide allow is granted to neither. A deny or ask rule covers the server's tools and also every tool whose full name continues `mcp__<server>__`, as measured on the comparator for server rules (case `n-deny-short`); this broader reading is safe there. A rule that names a tool exactly still allows that tool.

**Amended 2026-12-17 — a star in a rule's tool name.** A star may stand anywhere in a rule's tool name; the forms already accepted keep their meaning. In a deny or ask rule the star makes a pattern over the tool's full name: the pieces between stars occur in order, the first starts the name and the last ends it, no other character is special, the comparison keeps case and `?` is no wildcard (Ryuzi does not parse a rule whose tool name holds `?`, so it removes nothing, as case `p-deny-question`). A rule without content applies to built-in tools too: `Ba*` removes the shell tool and with it Monitor (case `p-deny-builtin`), and a lone `*` removes every tool (case `p-deny-anything`). In an allow rule a star is accepted only in the tool part after a literal server name; every other allow rule with a star is refused by the `/permissions` Allow tab with its existing malformed-rule text, and one read from settings or the command line allows nothing. An allow rule in that star form is also a pattern over the tools of the server its text starts with, while the tool's owner must be known and unique and the rule's text must start with `mcp__<owner>__`; so `mcp__ts__x__*` names the whole server `ts__x` and also allows `x__echo` of `ts` (cases `p-allow-nested`, `p-allow-nested-two`; the deny form removes it, `p-deny-nested`). This corrects the sentence above that an allow is granted by the server the tool belongs to and by nothing else: the owner must still be known and unique and the text must still start with the owner's prefix. What stays stricter is that two configured servers whose names coincide after `:` becomes `_` get no server-wide allow, and a bare allow rule whose name holds `__` is one tool's exact name; what stays wider is that a deny or ask rule covers every name continuing `mcp__<server>__`.

**Amended 2026-12-28 — a server in a definition's `disallowedTools` (the orchestrator's ruling under the owner's delegation).** An entry of an agent type's `disallowedTools` that starts with `mcp__` is read as a deny rule of this record: `mcp__<server>` or `mcp__<server>__*` takes every tool of that server from the sub-agent, which is neither offered them nor finds them with ToolSearch, and whose call of one is refused as a call of a tool there is not (`tests/fixtures/background/agent-mcp-servers-print.json`, `session-disallowed` and `session-disallowed-star`). It holds for the sub-agents of the type and not for those they start (ADR 0066, the note of this date).

**Amended 2027-01-01 (one parameter of a tool).** A deny or ask rule in a settings file may hold one parameter of a tool server's tool after the tool's name, in the form `mcp__<server>__<tool>(<parameter>:<pattern>)`, as the reference has it since 2.1.352. The parameter narrows the rule to the calls whose value matches. It changes nothing in how the tool and its server are named. An allow rule of this form is accepted only where the recording of 2.1.358 accepts it.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Cases of measurement `server-rules`: deny and ask `p-deny-mid`, `p-deny-lead`, `p-deny-two`, `p-deny-other`, `p-deny-case`, `p-deny-question`, `p-deny-server`, `p-settings-deny-server`, `p-deny-every`, `p-deny-builtin`, `p-deny-anything`, `p-settings-deny`, `p-settings-ask`, `p-deny-nested`; allow `p-allow-mid`, `p-allow-other`, `p-allow-server`, `p-settings-allow`, `p-settings-allow-server`, `p-allow-nested`, `p-allow-nested-two`; also `g-allow-tool` and `g-deny-tool` for a star in the tool part. Read from the comparator's code, not measured: the order of the pattern's pieces, the lower-case comparison of a rule starting `mcp__plugin_*_`, the refusal text `Wildcard tool name "<rule>" is not supported in allow rules`, and that a rule with parentheses is never matched as a pattern over tool names. Not measured, kept: a name with a star and content in parentheses is no rule; a star in an agent file's `disallowedTools` is no pattern (ADR 0066 amended).

Evidence: the comparator measurement `server-rules`; offline tests in `crates/ryuzi-engine/src/domain/permission/types.rs` (`a_rule_names_a_whole_tool_server`, `tool_name_patterns_allow_only_on_the_named_server`), `crates/ryuzi-engine/src/domain/permission/policy.rs` (`an_allow_rule_for_a_tool_server_allows_its_tools`, `mcp_rules_follow_the_owner`, `mcp_allow_matches_exact_tools_and_servers_with_underscores`, `a_deny_rule_for_a_tool_server_disables_its_tools`, `an_ask_rule_for_a_tool_server_asks_before_an_allow_rule_and_the_mode`, `tool_name_patterns_deny_and_ask`, `tool_name_patterns_guard_builtins_without_granting_them`) and in `apps/cli/tests/common/mcp.rs`, `apps/cli/tests/common/mcp_project.rs` and `apps/cli/tests/common/mcp_plugin.rs`. Open: the differences and points in the compatibility register.
