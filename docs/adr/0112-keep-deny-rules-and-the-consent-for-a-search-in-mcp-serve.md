# 0112. Keep deny rules and the consent for a search in `mcp serve`

- Status: accepted
- Date: 2027-01-02
- Decided by: the owner
- Kind: parity for the calls that run without a question; deliberate difference for deny rules and WebSearch
- Deviates from reference: yes: a deny rule stops a client's call, and WebSearch needs an allow rule
- Spec: f11/R36
- Amends: none
- Amended by: none
- Superseded by: none

## Context

`mcp serve` offers the built-in tools to another program, the client, over stdio. Nobody can answer a question there. The reference build 2.1.358 runs every call of the client and checks no permission. Deny rules, ask rules, the permission mode and a PreToolUse hook that blocks do not stop Bash, Edit, Write, WebFetch or WebSearch ([recorded calls](../../tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json), cases `*+deny*`, `*+ask`, `*+mode-*` and `*+hook-blocks`).

A person who starts `mcp serve` gives the client the tools on purpose, so a run without a question is what they asked for. A deny rule is different: the person wrote down that this call must not happen. Ryuzi sends a search to a service of its own choice, and [ADR 0057](0057-send-web-search-to-a-named-search-service-for-every-model.md) lets nothing leave the machine for it without an explicit grant.

## Decision

- A client's call runs without an allow rule and without a question, as in the reference. Ask rules, the permission mode and PreToolUse hooks do not stop it.
- A deny rule stops the call before anything runs. The deny rules are those that a print run in the same folder applies, from every settings source, and they are matched in the same way. The calls of a sub-agent that the client's Agent call starts are under them too.
- A refused call is answered as a tool error, a result with `isError` true. Its text is the one that the Model gets in a print run for the same refused call. The server goes on.
- WebSearch runs only with a WebSearch allow rule, as ADR 0057 and [ADR 0053](0053-require-explicit-permission-for-anthropic-web-search.md) say. Without one the call is refused in the same form and nothing is sent.

## Options not chosen

- **The same as the reference.** A deny rule would protect a person in every other way of using Ryuzi and not here, with no word about it.
- **All permission checks.** Without a person to ask, almost every call would be refused until the user wrote allow rules, and clients that work with the reference would fail.

## Consequences

- A PreToolUse hook is no guard for `mcp serve`. Whoever wants to stop a call there writes a deny rule.
- The fixture stays the record of the reference. Its cases with a deny rule and its WebSearch case without an allow rule are this difference.

## Evidence

- `tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json`, recorded from 2.1.358 on 2027-01-02.
- The owner's answer of 2027-01-02.
