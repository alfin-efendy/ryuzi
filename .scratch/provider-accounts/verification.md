# Provider accounts verification

Branch `feat/provider-accounts` in the separate `ryuzi-provider-accounts` worktree, based on `83ec7f1`. Integration is pending. The [handover](../full-product/provider-handover.md) remains the source of truth for ownership.

## Try it in a terminal

Use `ryuzi auth setup` at the command line or `/connect` in the TUI. The examples below use invented labels. A model test sends a fixed sample and may count toward usage. Use `auth test` for a connection check with no inference.

```text
ryuzi auth login openai --account personal --method oauth
ryuzi auth login openai --account work --method api_key
ryuzi auth accounts openai
ryuzi auth use openai personal
ryuzi auth move openai personal up
ryuzi auth test openai --account personal
ryuzi auth models openai --account personal
ryuzi usage openai --account personal
ryuzi auth models opencode-free
ryuzi combo set daily weighted openai:personal:MODEL_A@3 openai:work:MODEL_B@1
ryuzi combo list
ryuzi -p "Hello" --model combo::daily
```

For manual browser launch append `--no-browser` to OAuth login. Open the displayed URL on the same machine within five minutes. Keep callback URLs and login material private. Credentials are stored using Windows DPAPI. Removing an account disconnects it locally. Remote revocation is not offered for any saved sign-in: `auth logout --account NAME --revoke` rejects before changing anything rather than deleting locally under a revocation claim. Manage app permissions, usage limits and credit access in [ChatGPT settings](https://chatgpt.com/settings/usage).

In print mode an explicit `--account` selects that saved account. Otherwise a process API key precedes a saved default. A Combo uses only its explicit targets. Mixing a plan account and API key can change billing. A deleted target must be edited even if its old label is reused.

On print resume, Ryuzi checks the recorded recipient against the Provider, endpoint and account revision or environment-key fingerprint. For a changed recipient, a legacy or mixed history, or a Combo without a single confirmed recipient, start a new Session. Bare logout with a configured Combo or public Model refuses to remove a saved credential. Name the account explicitly.

In `/connect`, select OpenAI and highlight a saved label. Enter uses it and makes it the default. Press `s` for this Session only, `n` to rename, `d` to remove or `c` to check the connection. Use `ryuzi auth move openai personal up` to reorder accounts. Open `/models` to choose a Model or Combo, or choose “New combo…” to build one. Press `r` to reload catalogs. Esc cancels a pending reload. Inference tests use `ryuzi auth models openai --test MODEL` or `--test-all` and may incur charges. See `/usage` for subscription usage.

## Registered subscription accounts

The [ADR 0017 amendment](../../docs/adr/0017-live-proof-against-a-local-ollama-server.md) preserves the legacy capabilities. Under the owner amendment of 2026-12-12, Claude subscription and registered Codex use the public first-party OAuth registrations fixed in the build (`enrollment.rs`): no `RYUZI_CLAUDE_CLIENT_ID`/`RYUZI_CODEX_CLIENT_ID` environment override exists. The Claude constants (authorize/token hosts and exchange shape as 9router's live client sends them; client id and loopback callback as Claude Code 2.1.337 sends them) and the Codex constants were checked against the reference 9router, Claude Code 2.1.337, and Codex sources. Ryuzi still performs its own PKCE login and never reads another client's stored tokens.

The terminal lists Claude and Codex subscriptions independently. The direct ChatGPT (SIWC) login was removed on 2026-12-13, after the registered Codex subscription sign-in and a live reply succeeded on the owner's subscribed account. Its loopback listener, browser launch, random, and form helpers remain as `loopback.rs` for subscription enrollment. A saved SIWC account is rejected before dispatch with a sign-in-again message and is never silently rebilled.

The subscription request identity was then strengthened against the reference OmniRoute implementation (itself beyond legacy Ryuzi and 9router), keeping Ryuzi's own identity where a transform would rewrite user content: the Claude billing header is now signed with Claude Code's xxHash64 CCH (placeholder replaced over the model/max_tokens-emptied body view, seed-verified against the reference vectors), entrypoint is `cli`, the mid-conversation-system beta is added only when a system turn is actually kept, tool names are remapped to first-party casing instead of suffixed with decoys beside them, the device identity is generated once at sign-in, persisted in the grant and carried across refreshes, the account UUID comes from the bootstrap endpoint with a stable derivation as fallback, and sessions are stable per device identity instead of per request. New Claude sign-ins request the sessions/mcp scopes and both sign-ins send `prompt=login`. Codex requests carry the platform-shaped User-Agent, a per-account session shared by the `session_id` header and `prompt_cache_key`, reasoning summary plus encrypted-content include (with `ultra` mapped to `max`), and tool schemas stripped of the regex patterns the backend rejects. Deliberately not adopted: zero-width-joiner obfuscation and system-transform paragraph removal (they rewrite user/system text), adaptive-thinking injection (the disabled-thinking shape is live-proven), and live client-version discovery (the pins, Claude Code 2.1.337 and Codex 0.167.1, are newer than the references' floors). After the change, live prompts and a Read tool call succeeded on both subscriptions (2026-12-13).

For an enrolled account, quota refresh reads plan windows and stores a snapshot for the account revision. The reset action displays available credits and a one-time choice. Only an explicit confirmation can redeem that choice. The client rechecks the selected credit, prevents duplicate submission and requests the refreshed balance. An ambiguous result requires checking usage before another confirmation.

Loopback tests cover inference and listing formats, usage, expired or changed offers, concurrent confirmation and redemption outcomes, the subscription request identities (headers, subscription body, account binding), and the login URL/callback denial path for both subscriptions. Grant validation and credential rotation use synthetic inputs. Live proof on the owner's subscribed accounts (2026-12-13): Claude subscription sign-in, model listing (14 models), replies from claude-haiku-5-5, claude-haiku-4-5-20251001 and claude-sonnet-4-6, and a quota read; Codex subscription sign-in, model listing (8 models), a reply from gpt-5.6-luna, and a quota read showing two available reset credits. No reset credit was redeemed, and refresh was not exercised live because both tokens were fresh. The [migration ticket](issues/03-legacy-subscription-parity.md) remains open for refresh-after-expiry and live redemption.

Antigravity was added the same day following 9router and OmniRoute: Google loopback sign-in (`prompt=consent`, PKCE, the desktop client's public registration fixed in the build), `loadCodeAssist` project bootstrap persisted into the grant at sign-in (with onboarding when no project exists yet), `v1internal` envelope inference on the daily endpoint with the hub User-Agent, system-prompt identity rewrites for competing-agent lines, thought-signature caching with the default signature backfilled on the first function call of a turn, schema cleaning that keeps every property name, `fetchAvailableModels` listing, and quota from model `quotaInfo` plus the weekly summary groups. Live proof on the owner's Google account (2026-12-13): sign-in, 28 listed models, replies from gemini-3.1-flash-lite and claude-sonnet-5-5-low, a Read tool call, and a quota read. Deliberately unlike the references: no `requestType:"agent"` (9router's bare-429 finding), no tool suffix/decoys (names are remapped to first-party casing only when they read third-party), and no live version discovery (the hub UA pin is static).

## Rate limits and Codex resets

`ryuzi usage PROVIDER --account LABEL` and `/usage` show subscription usage. Ryuzi also tracks per-Model limits observed on native inference responses. The profile file `rate-limits.json` associates counters with the saved account ID and credential revision. The CLI reports observation age. Positive readings expire at their reported reset or after five minutes, whichever comes first. Confirmed exhaustion with a future reset blocks the target until that reset or a new positive reading for the same window. Without a reset time the five-minute expiry applies. [Anthropic](https://platform.claude.com/docs/en/api/rate-limits) reports absolute times and [OpenAI](https://developers.openai.com/api/docs/guides/rate-limits) reports durations. The three quota strategies use the most constrained fresh window. A missing observation cannot establish a subscription balance.

To review resets in the browser use `ryuzi usage reset-credit openai --account personal --open`. For supported accounts `/usage` offers reset credits with confirmation. Check the signed-in account and workspace in your browser. [OpenAI's reset instructions](https://help.openai.com/en/articles/20001498-how-resets-work-in-codex) explain how to review coverage and confirm a banked reset. The `--open` option only opens the usage page.

Local Codex source at `640a5d9e24` gates redemption on `uses_codex_backend()` in `codex-rs/app-server/src/request_processors/account_processor/rate_limit_resets.rs`. Its separate backend client takes a redemption request ID and optionally a specific credit ID. The operation distinguishes success, nothing to reset, no credit and previously redeemed. The Ryuzi grant targets `https://api.openai.com/v1` for [direct inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference). No Codex backend grant was established. No CLI delegation or token import is involved.

## Budget and effort

Example global `settings.json` entries follow. Replace the sample Model and rates with the exact ID and applicable billing terms. Project files cannot set these prices.

```json
{
  "modelSettings": {
    "openai::example": {
      "effortLevels": ["low", "medium", "high"],
      "defaultEffort": "medium",
      "effortCaps": {"xhigh": "high"}
    }
  },
  "modelPricing": {
    "openai::example": {
      "inputUsdPerMillion": 1,
      "outputUsdPerMillion": 4,
      "cacheReadUsdPerMillion": 0.1
    }
  }
}
```

Use `r` in `/models` to reload available levels. Adjust effort with Left and Right or open `/effort`. Enter saves the user default and `s` applies to this Session only. Max is Session-only. Use `/effort auto` to clear the override. Print accepts `--effort med`. Unknown argument values produce a warning and leave the default in effect. A recognized level that the Model cannot use requires an explicit cap or another choice. For Anthropic, add `maxOutputTokens` and a `betas` array to each Model entry to specialize the primary and fallback requests. Explicit `--betas` takes precedence.

`--max-budget-usd 0.25` checks reported usage after each reply. A single request may exceed the budget. Missing base pricing for a billable target prevents dispatch. Missing input or output counts and missing charges for recorded usage stop further paid dispatch under a budget. Explicit zero counts are valid. Optional rates are `cacheWriteUsdPerMillion`, `cacheWrite1hUsdPerMillion`, `cacheWrite5mUsdPerMillion`, `webSearchUsdPerRequest` and `webFetchUsdPerRequest`. These estimates depend on user-supplied rates.

## Evidence and open work

The D52 record edits clarify the origin notice, temporary root evidence, helper check, launch errors and login rule. They leave behavior unchanged. Owner review and integration remain pending. D45, D46 and D49 through D51 still need owner decisions as described in the handover.

| Scope | Evidence and remaining work |
| --- | --- |
| P06, P07 | Account precedence and identity checked through the packaged binary in `tests/provider_accounts.rs`. DPAPI, migration and stale revision checks in `credentials.rs`. |
| P08, P10 | Scripted interruption after the first delta, deferred account changes, queued input and tool permission precedence tested in the shell. Partial text marked aborted in Anthropic stream output. `--max-turns` preserves tool results. Three consecutive 529 responses trigger configured fallback and usage follows the responding Model. `--max-budget-usd` checks trusted rates and `/effort` reads model-specific choices. Automatic empty-reply continuations without a usage checkpoint, journal fallback events and some comparator checks remain open. |
| P09 | Loopback OpenAI request, stream, tools, retries, history, JSON records and six pseudo-console checks. |
| P11 | The ignored live test in `tests/terminal_live.rs` exercised three local Ollama prompts, including history consent before the provider switch. First draw timing remains unverified. |
| P12 | Claude subscription and registered Codex sign-ins, model listings, minimal live replies and quota reads succeeded on the owner's subscribed accounts (2026-12-13; see Registered subscription accounts). The earlier direct ChatGPT (SIWC) trial in an isolated profile also succeeded, but that login path was removed after the Codex proof. Refresh tested offline and on loopback, not yet live after expiry. No reset credit redeemed and no remote revocation attempted. |
| OpenCode Free | A live catalog check returned ten eligible zero-price models. Protocol selection and refusal handling tested locally. No live generation proof. |
| Combo | Six strategies tested with deterministic state. Loopback checks cover exhausted-account avoidance and replacement of credentials. Unreported quota stays unknown. No reset credit operation was attempted. |

OpenAI's [Sign in with ChatGPT registration](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) was the earlier direct path; it was removed after the registered Codex subscription was live-proven (2026-12-13). Codex subscription quota and reset credits run on the registered Codex grant. The ChatGPT [usage settings](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions) page remains what `reset-credit --open` opens for a Codex account; opening it never spends a credit.

Claude API keys remain available independently of subscription enrollment. A Ryuzi Claude subscription grant was verified live on 2026-12-13 (sign-in, listing, replies, quota read). See [Anthropic's third-party guidance](https://support.claude.com/en/articles/13189465-log-in-to-your-claude-account). [Google's Antigravity FAQ](https://antigravity.google/docs/faq/) excludes direct use of its OAuth credentials outside the official runtime. The requested native Antigravity integration remains unavailable.
