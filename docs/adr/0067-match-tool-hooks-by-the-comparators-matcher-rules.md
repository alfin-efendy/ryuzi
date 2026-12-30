# 0067. Match tool hook groups by the comparator's matcher rules and tell about expressions Ryuzi cannot test

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: an expression with look-around or a back-reference is not run, and the person is told once
- Spec: f10/R4
- Amends: none
- Amended by: none
- Superseded by: none

## Context

None recorded.

## Decision

For the tool events PreToolUse, PostToolUse and PostToolUseFailure, a group's matcher is read as the comparator reads it. An absent matcher, an empty string or `*` matches every tool. Text made only of ASCII letters, digits, `_`, space, `|`, `,` and `-` is a list of whole tool names split at `|` and `,`; a list that holds no name matches nothing. Each listed older tool name stands for the current one (`Task` for `Agent`, and the table `OLDER_NAMES` in `crates/ryuzi-engine/src/adapters/output/hooks.rs`). Any other text is a regular expression tested anywhere in the tool name and in each of its older names; an invalid expression matches nothing and says nothing. On a tool event a matcher that is not a string is dropped with the notice below. SessionStart keeps its anchored source matcher, and UserPromptSubmit and Stop ignore matchers.

An expression the regex library cannot test, one with look-around or a back-reference, is not run. The person is told once on standard error for each such matcher: `A {event} hook was not run: Ryuzi cannot test its matcher "{matcher}" (it is not a string, or it uses look-around or a back-reference).` This is a deliberate difference: the comparator runs such groups. The notice is Ryuzi's own, and it is also given for some texts the comparator itself refuses; a text with look-around that is also otherwise invalid is reported when the look-around comes first (accepted). A first fault that is a flag group without a colon or a group named with `(?P<` before the look-around makes the expression not valid, and nothing is told. The expression syntax follows the regex library apart from these rules; its differences from the comparator's engine are in the compatibility register.

**Amended 2026-12-17 — the class forms `[]` and `[^]` and a bracket inside a class.** Before an expression is parsed and compiled, these forms are rewritten into what the regex library reads the same way: `[]` becomes a class that fits no character and `[^]` a class that fits every character, line breaks included. The walk follows the comparator's class rule: a backslash escapes the next character, a class opens at an unescaped `[` outside a class and closes at the first unescaped `]`, and inside a class a `[` is a member rather than a nested class, so `[]a]` is the empty class followed by the literal `a]` (it fits nothing) and `[a[b]` fits one of `a`, `[` and `b`. An escaped `\[` is not a class opener, `\[]` fits `[]` and `[\]]` stays one class holding `]`. The rewritten text is used for the syntax tree, the refusal checks and the compiled expression; the notice for an untestable expression still shows the text as written. An expression with `[]` or `[^]` and look-around is therefore not run and gets the one notice as before. This closes the register's difference about the class forms `[]` and `[^]` with look-around.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: measurement M on the comparator (lists and expressions, with a `Task` older-name case; older names other than `Task` and server tool names were not measured; no fixture recording holds an expression), offline tests `tool_matcher_lists_and_expressions`, `tool_matcher_refusals_inside_an_expression`, `tool_matcher_older_names`, `tool_matcher_names_of_a_server_tool`, `tool_matcher_that_is_no_string`, `tool_matcher_limits`, `tool_matcher_empty_class`, `tool_matcher_negated_empty_class`, `tool_matcher_literal_brackets` and `tool_matcher_empty_class_before_lookahead` in `crates/ryuzi-engine/src/adapters/output/hooks.rs`, and replays `matcher_lists_and_expressions`, `matcher_ryuzi_cannot_test_is_told_once`, `matcher_lists_and_expressions_after_write_and_a_failed_bash` and `matcher_ryuzi_cannot_test_names_its_event` in `apps/cli/tests/print/pre_tool.rs` and `apps/cli/tests/print/post_tool.rs`.
