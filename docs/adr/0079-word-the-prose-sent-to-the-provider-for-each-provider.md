# 0079. Word the prose sent to the Provider for each Provider

- Status: accepted
- Date: 2026-12-18
- Decided by: the owner
- Kind: deliberate difference, within ADR 0025's
- Deviates from reference: yes: the prose sent to the Provider may differ by Provider
- Spec: product-parity/D21
- Amends: 0025 (its "Prose sent to the Provider" part only)
- Amended by: none
- Superseded by: none

## Context

[ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) keeps the comparator's tool interface and its short functional result texts. It makes the longer prose sent to the Provider Ryuzi's own: tool descriptions, system-prompt text, long guidance paragraphs in tool results and bundled prompts. It names one Ryuzi wording for every Provider.

Ryuzi sends requests to several Providers: Anthropic, OpenAI and Codex, Antigravity, and OpenCode ([ADR 0014](0014-providers-and-subscription-login.md)). Each Provider's Models follow instructions written in their own style best. On 2026-12-18 the owner was asked how that prose is made for each Provider. The owner chose "Ryuzi tulis, per Provider": Ryuzi writes the prose itself and words it for each Provider.

## Decision

- The prose sent to the Provider stays Ryuzi's own, as ADR 0025 decides. Ryuzi may word it for each Provider, so that each Provider's Models follow it well.
- Every wording carries the same behaviour and the same facts: the same tools, inputs, rules and results, and the same facts in a long result text (for example an ID, a file path and how to read the file).
- The tool names, the input keys and their types, the permission-rule syntax and the short functional result texts stay the comparator's for every Provider ([ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), with [ADR 0003](0003-substitute-identity-in-root-help.md)'s identity substitution).
- No wording copies another client's text, tool definitions or prompt markers. [ADR 0017](0017-live-proof-against-a-local-ollama-server.md) still applies.
- Each Provider's wording sits beside that Provider's wire identity, in the one module that holds it ([ADR 0071](0071-keep-each-providers-wire-identity-in-one-module.md)). A Provider without its own wording uses the default Ryuzi wording.

## Options not chosen

- **Copy each Provider's own client text**: Claude Code's prompts for Anthropic, Codex's prompts for OpenAI, and so on. This would need ADR 0025 and ADR 0017 changed, and ADR 0017 forbids sending another client's tool definitions or prompt markers to pass that client's gate.
- **One Ryuzi wording for every Provider**: simpler, but it ignores how differently each Provider's Models follow instructions.

## Consequences

- A test that compares prose sent to the Provider compares the facts it carries and its functional part, not its words, for every Provider.
- A ticket that writes such prose writes the default wording. A Provider's own wording is a change of that Provider's module, with the same facts.

## Evidence

The owner's answer of 2026-12-18 to the question on prose for each Provider: "Ryuzi tulis, per Provider (Rekomendasi)".
