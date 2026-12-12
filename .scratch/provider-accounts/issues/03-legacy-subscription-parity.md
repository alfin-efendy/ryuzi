# Preserve Claude subscription access and Codex quota and resets during migration

Status: needs-info
Milestone: Provider accounts
Blocked by: Owner confirmation for a live reset redemption; token refresh after expiry
Integrated: pending

## Acceptance

Keep these capabilities open until the terminal workflows match the legacy behavior. The direct ChatGPT sign-in was kept working until the Codex subscription was live-proven, then removed per the owner instruction below.

- [ ] Claude subscription accounts can sign in, reconnect, refresh, list Models, send a prompt and inspect usage under Ryuzi's own identity. Show the ADR 0014 warning. Verify that API billing is never silently selected.
- [ ] A named Codex connection reports subscription windows, reset times and available reset credits, including unavailable and zero-credit states. A rate-limit header from an API call cannot stand in for plan usage. Changing accounts while refreshing must discard stale results.
- [ ] CLI and TUI confirm the account and covered reset before spending. Cancellation sends no redemption. Duplicate submission and authentication retry consume at most one credit per confirmed operation. Distinguish success, already redeemed, no credit and nothing to reset. Refresh the same account afterward. Opening a browser does not count as redemption.
- [x] After the Codex subscription path above is live-proven on a subscribed account, remove the direct ChatGPT (SIWC) login (`chatgpt.rs` sign-in/refresh/revoke and its dispatch in `openai.rs`, `catalog.rs`, `credentials.rs`, `accounts.rs`, and the TUI setup rows). Keep the loopback listener, browser launch, random, and form helpers that subscription enrollment shares. Done 2026-12-13: the module is now `loopback.rs`; a saved SIWC account is rejected before dispatch with a sign-in-again message.
- [x] Subscription client registrations are fixed in the build; the `RYUZI_CLAUDE_CLIENT_ID`/`RYUZI_CODEX_CLIENT_ID` compile-time overrides are removed.

## Evidence

Legacy checkout `reference/ryuzi` at `aa26beb`, relative to `crates/core/src` unless specified.

| Capability | Legacy implementation | Current gap |
| --- | --- | --- |
| Claude OAuth | `api/connections_api.rs:768`, `llm_router/registry.rs:483`, `llm_router/client.rs:1578`, `llm_router/quota.rs:626` | Live-proven 2026-12-13: sign-in, model listing, replies and quota read on the owner's subscription. Refresh after expiry and reconnect not yet exercised live. |
| Codex quota | `llm_router/registry.rs:522`, `llm_router/quota.rs:581` | Live-proven 2026-12-13: sign-in, model listing, a reply and a quota read showing two available reset credits. No credit redeemed. |
| Codex redemption | `api/connections_api.rs:753`, `llm_router/quota.rs:675`, repo-root `apps/cockpit/src/hooks/useConnectionQuota.ts:87` | Confirmed redemption and balance refresh tested on loopback only. Live redemption intentionally not attempted: login does not authorize spending a credit. |

The source confirms implementation. Present-day provider acceptance still needs independent verification. Test all redemption outcomes on loopback. Live login consent does not authorize credit consumption. See [verification](../verification.md) and [native authorization](02-native-authorization.md).
