# 0056. Offer deferred tools directly until ToolSearch exists

- Status: superseded by 0058
- Date: 2026-12-14 (date of the first commit)
- Decided by: the owner
- Kind: delivery scope (agent's call)
- Deviates from reference: yes: the NotebookEdit, WebFetch and WebSearch schemas are sent with the other tools until ToolSearch exists
- Spec: none
- Amends: none
- Amended by: 0058
- Superseded by: 0058

## Context

Amended on 2026-12-14 by [ADR 0058](0058-load-deferred-tools-through-tool-search-in-a-form-every-provider-accepts.md), which supersedes this decision except for the last paragraph on checking the tool inventory from a real launch.

The owner decided this on 2026-12-14 after a live test on three Providers. The comparator keeps the NotebookEdit, WebFetch and WebSearch schemas out of an ordinary request and loads them through ToolSearch; the [network tool](../../tests/fixtures/authorization/web-tools-print.json) and [notebook](../../tests/fixtures/authorization/notebook-edit-print.json) contracts record the deferred schemas. Ryuzi followed the first half without the second. The ticket that discovers deferred tools with ToolSearch is not delivered, so a Model never saw the three tools. Asked to change a notebook cell, it edited the file as JSON through other tools.

## Decision

Until that ticket is delivered, send the three schemas with the other tools whenever the tool is available to the Session. For that time this replaces the sentence of [ADR 0053](0053-require-explicit-permission-for-anthropic-web-search.md) that keeps the WebSearch schema deferred in ordinary requests. Nothing else in ADR 0053 changes: WebSearch still needs its explicit grant, and it still serves only the Anthropic account and Model that asked. The context report counts the three with the other tools and lists no deferred tools.

One predicate in the application layer names the tools the comparator defers. That ticket puts the deferral back in the change that delivers ToolSearch.

A scripted reply that calls a tool does not show that a Model is offered the tool. Every tool a Model may call needs a check that a request from a real launch path offers it or announces it.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

None recorded.
