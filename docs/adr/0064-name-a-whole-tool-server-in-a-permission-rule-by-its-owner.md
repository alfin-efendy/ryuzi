# 0064. Name a whole tool server in a permission rule, by the server a tool belongs to

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: an allow rule is granted by the server the tool belongs to
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The reason is that a tool's name alone does not say which server owns it, and an allow must not reach another server's tool: matching by the text of the name for allow too, as before, allowed the tool `b__c` of the server `a` under a rule written for the server `a__b`. Deny and ask keep the comparator's broad reading because broad is the safe side.

## Decision

A tool of a tool server has the full name `mcp__<server>__<tool>`. A rule `mcp__<server>` or `mcp__<server>__*` names the whole server; `mcp__*` and `mcp__*__*` name every server. A bare rule whose name holds `__` is one tool's exact name and never a server; a server whose name holds `__` takes the `__*` form. A server-wide allow covers exactly the tools of the server of that name and never every server.

An allow rule is granted by the server the tool belongs to, not by the text of its name: a tool owned by another server is not allowed under a rule that could also be read as its name, and when two configured servers have the same name after `:` becomes `_`, a server-wide allow is granted to neither. A deny or ask rule covers the server's tools and also every tool whose full name continues `mcp__<server>__`, as measured on the comparator for server rules (case `n-deny-short`); this broader reading is safe there. A rule that names a tool exactly still allows that tool.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: the comparator measurement `server-rules`; offline tests in `src/domain/permission.rs` (`a_rule_names_a_whole_tool_server`, `an_allow_rule_for_a_tool_server_allows_its_tools`, `mcp_rules_follow_the_owner`, `mcp_allow_matches_exact_tools_and_servers_with_underscores`, `a_deny_rule_for_a_tool_server_disables_its_tools`, `an_ask_rule_for_a_tool_server_asks_before_an_allow_rule_and_the_mode`) and in `tests/common/mcp.rs`, `tests/common/mcp_project.rs` and `tests/common/mcp_plugin.rs`. Open: the differences and points in the compatibility register.
