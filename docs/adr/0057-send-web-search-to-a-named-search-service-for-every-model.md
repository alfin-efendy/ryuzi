# 0057. Send WebSearch to a named search service for every Model

- Status: accepted
- Date: 2026-12-14 (date of the first commit)
- Decided by: the owner
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: WebSearch goes to a named search service for every Model
- Spec: f08/R19
- Amends: 0053
- Amended by: none
- Superseded by: none

## Context

[ADR 0053](0053-require-explicit-permission-for-anthropic-web-search.md) offered WebSearch only in a Session that Anthropic answers, through that Provider's hosted search. The owner decided on 2026-12-14 that WebSearch works for every Model through a search service that Ryuzi calls itself, with a key that is optional, and that the hosted search is removed. This replaces the third paragraph of ADR 0053. Its rules about consent stand and now apply to the service.

This is a deliberate difference from the comparator, which answers a search with a second request to its Provider ([print](../../tests/fixtures/authorization/web-tools-print.json), [interactive](../../tests/fixtures/authorization/web-tools-120x40.json)). The question's rows and the consent cases stay compared with those fixtures.

## Decision

### The service and the setting

The application layer owns a search port, and WebSearch calls it whatever Provider answers the Turn. No Provider takes part in a search. The first service is Exa, through its public MCP endpoint. The setting `webSearch` is `exa` (the default) or `off`. With `off` the tool is not offered and a call is refused.

The choice is the user's. Only the user's own settings file can turn search on. The shared project file and the local project file can turn it off and nothing else: a repository can check either file in, and neither may undo a person's `off`, supply a key or name another endpoint, because each of those would let a repository decide whether and where a person's queries go. A settings file that is skipped for an invalid value sets nothing here either.

### Consent

Nothing leaves the machine before a person agrees. The question shows the query, any domain list and the service that will receive them. A person may allow one invocation, save a WebSearch rule or refuse. Print mode needs an explicit WebSearch grant. A shared project allow, workspace trust, permission to fetch a page and bypass mode alone release nothing. The saved rule names the tool, not the service.

### What is sent

A search sends the query, the number of results, the domain list if the call has one and Ryuzi's own client name. It sends no history, no workspace content and no Session or Model name. An optional key is read from `EXA_API_KEY` in the launch environment, trimmed, and sent as a header, never in the URL. Without a key the service limits use by network address, and Ryuzi says so when the limit is reached.

The endpoint is fixed, so the question always names where a query goes. `RYUZI_EXA_URL` in the launch environment replaces it only with a loopback HTTP address, which is what the tests use.

### Limits

One request per search, 25 seconds, 256 KB, no redirect. Only the answer to that request is accepted. A failure is an unsuccessful call with Ryuzi's own sentence or the service's error text. Cancelling stays local to the Turn. A search adds nothing to the Provider's usage counts.

The result's text comes from pages the service read. Control characters are removed from every field and every error of the service, and a key the service echoes is replaced, before the Model, the Session's record or the screen receives them. The Model receives the result as a tool result, like a fetched page.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

The service's documentation states that the hosted endpoint works anonymously with rate limits. On 2026-12-14 the tool list, a search and a search with a domain list were answered without a key to a client that named itself Ryuzi. The tests use loopback mocks and send no public query.
