# 0053. Require explicit permission for Anthropic WebSearch

- Status: accepted
- Date: 2026-12-13 (date of the first commit)
- Decided by: the owner
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: nothing is sent before explicit permission, and only an Anthropic account and Model may search
- Spec: none
- Amends: none
- Amended by: 0056; 0057
- Superseded by: none

## Context

The owner selected Anthropic with explicit permission on 2026-12-13. This resolves the Provider question in [ADR 0042](0042-fetch-without-the-hosted-domain-check.md). The [print](../../tests/fixtures/authorization/web-tools-print.json) and [interactive](../../tests/fixtures/authorization/web-tools-120x40.json) contracts show a client Action followed by a separate Messages request. Anthropic's [server tool contract](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool) describes the result and error blocks.

## Decision

A query can disclose private information. Show the query and any supplied domain filter before asking for consent. A person may allow one invocation, save a WebSearch rule for this workspace, or refuse. Print mode needs an explicit WebSearch grant. Honor a named rule in user or local settings or on the command line. A shared project allow, workspace trust, permission to fetch a page and bypass mode alone cannot release a query. Deny and ask rules take precedence. The [permission model](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) still applies.

Use the Anthropic account and Model that requested the Action, including under a Combo. Send one query with the server tool and at most one domain filter. Omit conversation history, workspace context and local tools from that request. Refuse a different Provider before prompting or saving a rule. A different Provider cannot initiate a search or trigger a switch to Anthropic. The WebSearch schema stays deferred in ordinary requests, as measured. Discovery through ToolSearch is tracked separately.

Answer the original call with search text and public link fields. Leave encrypted page data out of the result. Report a server tool error as an unsuccessful call even if text follows it. Keep cancellation local to the running Turn.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

The paired checks use controlled responses and require no public search.
