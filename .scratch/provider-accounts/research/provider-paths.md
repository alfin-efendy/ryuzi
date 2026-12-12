# Provider paths in the local references

Inspected 9router at `1f3117cd`, OmniRoute at `27d9b3e2eb` and the uncommitted ryuzi_fail snapshot. Paths below are relative to those checkouts. Static dispatch evidence does not establish successful live access.

## How a Turn reaches an adapter

9router resolves a Combo, selects a connection, then calls the chat handler. A failed attempt can mark that connection unavailable for the Model. See `src/sse/handlers/chat.js` lines 143, 281, 315 and 387. The handler translates the request and selects an executor in `open-sse/handlers/chatCore.js` lines 220, 349 and 408. See `open-sse/executors/index.js` lines 40–96 for the dispatch table.

OmniRoute checks quota before selecting a connection and passes Combo work to a separate handler. See `src/sse/handlers/chat.ts` lines 1208 and 1258, `open-sse/services/combo/applyStrategyOrdering.ts` and `open-sse/executors/index.ts` lines 32–86 and 263.

Keep account eligibility separate from Combo order in Ryuzi. A target pins one account. If it fails, only an explicitly listed successor may receive history after the consent check. Never expand a named account into an implicit pool.

## Four routes

The registry paths below start at `open-sse/providers/registry/` in 9router and `open-sse/config/providers/registry/` in OmniRoute.

| Provider | 9router | OmniRoute | Consequence for Ryuzi |
| --- | --- | --- | --- |
| Anthropic | `claude.js` lines 16–22 and 47–75 describe Messages and OAuth. The entry is deprecated. | `anthropic/index.ts` lines 7–11 and `claude/index.ts` lines 16–24 separate API key from OAuth. | Reuse the Messages codec. Select the authorization method per account. Confirm eligibility and show the subscription warning under ADR 0014. |
| OpenAI | `codex.js` lines 21–41 declare a deprecated Responses route. `openai.js` defines separate API key access. | `codex/index.ts` lines 12–23 bind OAuth to Responses. A dedicated executor handles it. | Keep compatible Chat Completions. Add Responses events and tool handling for authorized ChatGPT accounts. Validate client registration before live proof. |
| Antigravity | `antigravity.js` lines 16–23 and 100 declare a deprecated custom format and OAuth. | `antigravity/index.ts` lines 13–20 and the dedicated executor separate model resolution and streaming. | Google login alone does not authorize Antigravity inference. Keep R7 blocked until a supported grant exists. |
| OpenCode Free | `opencode.js` lines 39 onward route individual Models by format. `opencode-zen.js` lines 31–33 describe three wire formats. | `docs/reference/REMOVED_PROVIDERS.md` line 54 records removal of keyless access. `opencode/zen/index.ts` line 11 uses a key. | Distinguish free pricing from anonymous access. Keep the ADR 0017 refusal path. Authenticated Zen restricted to verified free Models is a separate option requiring an owner decision. |

## Old Rust implementation

The old `crates/api/src/registry.rs` lines 8–23 and 257–264 define three Providers, methods and OpenCode protocol selection. Antigravity is absent. `provider_http.rs` lines 47–57 and 191–211 implement Messages and Responses encoding and streaming. The public HTTP code alone cannot prove subscription login.

The original locked offline check required a lockfile update. In a disposable copy, `cargo check --offline -p ryuzi-api` then failed with five errors in `crates/api/src/lib.rs`. Lines 11 and 15 lack delegate and tool_protocol modules. Line 31 imports missing registry names. Lines 140 and 145 expect Method::Cli and a Provider.api field absent from the registry. Use this snapshot for design examples only.

## Official access references

- [Anthropic third-party access and usage credits](https://support.claude.com/en/articles/13189465-log-in-to-your-claude-account)
- [Sign in with ChatGPT for eligible open-source applications](https://developers.openai.com/siwc)
- [Google Antigravity FAQ on third-party software](https://antigravity.google/docs/faq/)
- [OpenCode Zen authentication and per-model endpoints](https://opencode.ai/docs/zen)
