# 0080. Run live proof on OpenCode Free with a Model chosen at run time

- Status: accepted
- Date: 2026-12-18
- Decided by: the owner
- Kind: process, live Provider proof at seam S6
- Deviates from reference: no
- Spec: f04/R47; f04/R50; product-parity/D39
- Amends: 0017 (live proof at S6 only)
- Amended by: 0084 (terminal live tests only)
- Superseded by: none

## Context

[ADR 0017](0017-live-proof-against-a-local-ollama-server.md) used a local Ollama server to exercise two streaming adapters. The server is gone. OpenCode Free offers keyless access, but its list of free Models changes.

## Decision

Run S6 through Ryuzi's OpenCode Free Provider under the identity rules of ADR 0017. Each live test fetches the public catalog at `https://opencode.ai/zen/v1/models` through the engine. Use small synthetic prompts.

- Choose the first eligible Model in catalog order for the requested format, Anthropic Messages or OpenAI Chat Completions.
- If that format is absent, use the first eligible Model and report the format actually tested. An unreachable or empty catalog fails the test.
- For three prompts in one Session, switch to a different free Model before the third. This needs two distinct Models. Check the screen and the Session journal.

## Options not chosen

Pinning a Model ID would break the tests when the Provider removes that Model.

## Consequences

Live tests need network access and remain opt-in. A fallback leaves the missing adapter without live proof. A switch within one Provider needs no history-transfer consent. The offline three-prompt scenario still verifies cancellation, confirmation and history transfer across Providers under [ADR 0075](0075-release-history-to-another-provider-only-after-explicit-consent.md).

Subscription checks are unchanged.

## Evidence

The owner directed the change on 2026-12-18. The engine lists eligible Models in `catalog::free_models()`. The live tests in `apps/cli/tests/terminal_live.rs`, `print.rs`, `openai.rs` and `stream_json.rs` use that list.
