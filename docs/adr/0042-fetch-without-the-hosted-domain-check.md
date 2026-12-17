# 0042. Fetch an approved URL without the vendor's domain check, as ryuzi/<version>, and summarize with the helper Model

- Status: accepted
- Date: 2026-12-09
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference for the hosted domain check, as in [ADR 0016](0016-no-remote-managed-settings-or-policy-requests.md), [ADR 0022](0022-substitute-hosted-service-spans-in-hidden-option-messages.md) and [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md). Parity for the rest of the fetch, with the User-Agent substituted by [ADR 0037](0037-keep-protocol-keys-and-substitute-product-values.md)'s rule. The summarizing Model follows [ADR 0007](0007-no-model-request-before-a-submitted-prompt.md) and [ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md).
- Deviates from reference: yes: no request to a vendor domain-check service
- Spec: f08/R18
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D40 in the wave 8 report.

The action-authorization and settings-and-policy characterizations' wave 8 fixtures record WebFetch:

- **The domain check.** In [WebFetch and WebSearch, print](../../tests/fixtures/authorization/web-tools-print.json) (evidence `06b4c0ba-712b-4950-920a-c8641bdf7e1f`), `WebFetch(domain:127.0.0.1)` allows the call. The comparator then asks its vendor's API host whether the domain may be fetched (`CONNECT api.anthropic.com:443`, refused by the proxy). The `tool_result` becomes the error `Unable to verify if domain 127.0.0.1 is safe to fetch. This may be due to network restrictions or enterprise security policies blocking claude.ai.`, and the page is not fetched. In [the interactive fixture](../../tests/fixtures/authorization/web-tools-120x40.json) (`7c2f5e01-c87c-4d29-a61c-c348dad1f7d2`), the check runs after the user's Yes, and its refusal turns the approved fetch into the same error.
- **The fetch.** With the `skipWebFetchPreflight` setting, the comparator fetches the page. It fetches an http URL as https on the same port. With a trusted certificate it sends `GET /page.html` with `Accept: text/markdown, text/html, */*`, `User-Agent: Claude-User (claude-code/2.1.337; +<the vendor's support page>)` and `Accept-Encoding: gzip, compress, deflate, br`. It converts the page to Markdown and sends it with the call's prompt to `claude-haiku-5-5`, with no tools, and that reply is the `tool_result`. A later fetch allowed by a saved rule is served from its cache. [`WebFetch(domain:…)` rules](../../tests/fixtures/settings/webfetch-domain-rules-print.json) (`cc9dc6fe-d8b4-4b4e-9903-3d1e1a2f675a`) and [the WebFetch and Read prompts](../../tests/fixtures/settings/webfetch-read-ask-prompt-120x40.json) (`b4f08359-cd63-4db4-9011-3fb8215ae385`) were measured with `skipWebFetchPreflight` set, so that the comparator made no request to its vendor.
- **The helper Model.** The summary goes to the comparator's helper model, the one it also uses for session titles. In [the session-naming model under the helper variables](../../tests/fixtures/selection/session-naming-helper-variables-120x40.json) (`d7176ede-1d6a-4da0-a72b-40143f15fb88`), each case sets one of `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL`, and every helper request goes to that variable's ID or to the main model. By static reading the comparator has no settings key and no `CLAUDE_` variable for its helper model.

## Decision

**No domain check: deliberate difference.** Ryuzi makes no request to any vendor's domain-check service. The user's approval and the local permission rules decide: `WebFetch(domain:…)` and bare `WebFetch` rules in Ryuzi's settings files ([ADR 0005](0005-project-settings-under-ryuzi-directory.md)), `--allowedTools`, the permission mode and the prompt's choices. An approved fetch proceeds, as the comparator's does with `skipWebFetchPreflight` set. The `Unable to verify if domain …` error has no counterpart.

**The rest of the fetch: parity.** Schemes, redirects, size and time limits, the conversion to Markdown, caching and the shape of the result follow the comparator. An http URL is fetched as https on the same port, as measured. The request's other headers stay as measured.

**The fetcher's User-Agent** is `ryuzi/<version>`, the value ADR 0037 gives every request Ryuzi sends. It replaces `Claude-User (claude-code/<version>; +<support page>)`, which names the comparator's agent, product, version and vendor ([ADR 0017](0017-live-proof-against-a-local-ollama-server.md)).

**The summarizing Model** is the helper Model, resolved with ADR 0036's resolver. When no helper Model is configured, the active Model summarizes. The request goes only to the Active Model's Provider, as ADR 0007 rules for helper requests. Ryuzi's helper-model configuration takes its names from the comparator's by ADR 0004's mapping. The comparator's only names for it are `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL`. They belong to the Anthropic Provider, so [ADR 0004](0004-own-profile-and-environment-namespace.md) keeps them unchanged for that Provider, with the comparator's precedence between them. Because the comparator has no product variable or settings key for its helper model, the mapping yields no `RYUZI_` name or settings key. Ryuzi has no built-in model to fall back on ([ADR 0001](0001-parity-contract.md), [ADR 0020](0020-require-a-configured-model-in-print-mode.md)), so the fallback is the active Model.

Rationale: the domain check is a step of the comparator vendor's hosted service, like the safety check that ADR 0025 omits. Ryuzi cannot ask it without acting as the comparator, and refusing every fetch would leave the tool unusable. The user's approval and rules already decide whether a fetch may run, and they are what the comparator itself relies on when the check is switched off. The fetch's other rules change what the model receives, so they stay. A User-Agent that named the comparator would misreport which client fetched the page. Summarizing with the helper Model keeps the comparator's split between the main Model and a small helper. Falling back to the active Model keeps the tool working where no helper is configured, without a built-in model.

## Options not chosen

None recorded.

## Consequences

- The network-tool ticket clears WebFetch against the four fixtures above. The allowed case's comparator output with the check on (the error) is this deliberate difference. The comparator's output with `skipWebFetchPreflight` is the comparison.
- `skipWebFetchPreflight` has nothing to switch off in Ryuzi.
- Not measured, and needed before an implementation clears them: redirects, a host name without a dot, wildcard domains, binary or large pages, size and time limits, the cache's lifetime and a page the server does not serve.
- Not decided here: which Providers can serve WebSearch, which relies on the Provider's server-side `web_search` tool.
- The register's WebFetch rows point here.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
