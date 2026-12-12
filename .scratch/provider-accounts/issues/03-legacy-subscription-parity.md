# Preserve Claude subscription access and Codex quota and resets during migration

Status: needs-info
Milestone: Provider accounts
Blocked by: Native Ryuzi authorization for Claude subscription inference and Codex account operations
Integrated: pending

## Acceptance

Keep these capabilities open until the terminal workflows match the legacy behavior. The existing direct ChatGPT sign-in must keep working.

- [ ] Claude subscription accounts can sign in, reconnect, refresh, list Models, send a prompt and inspect usage under Ryuzi's own identity. Show the ADR 0014 warning. Verify that API billing is never silently selected.
- [ ] A named Codex connection reports subscription windows, reset times and available reset credits, including unavailable and zero-credit states. A rate-limit header from an API call cannot stand in for plan usage. Changing accounts while refreshing must discard stale results.
- [ ] CLI and TUI confirm the account and covered reset before spending. Cancellation sends no redemption. Duplicate submission and authentication retry consume at most one credit per confirmed operation. Distinguish success, already redeemed, no credit and nothing to reset. Refresh the same account afterward. Opening a browser does not count as redemption.

## Evidence

Legacy checkout `reference/ryuzi` at `aa26beb`, relative to `crates/core/src` unless specified.

| Capability | Legacy implementation | Current gap |
| --- | --- | --- |
| Claude OAuth | `api/connections_api.rs:768`, `llm_router/registry.rs:483`, `llm_router/client.rs:1578`, `llm_router/quota.rs:626` | Registered-client flow and native Messages tested in parts locally. No enrolled live account. |
| Codex quota | `llm_router/registry.rs:522`, `llm_router/quota.rs:581` | Native quota windows and Combo snapshots tested on loopback. The direct ChatGPT grant remains separate. |
| Codex redemption | `api/connections_api.rs:753`, `llm_router/quota.rs:675`, repo-root `apps/cockpit/src/hooks/useConnectionQuota.ts:87` | Confirmed redemption and balance refresh tested on loopback. Direct ChatGPT still opens settings only. |

The source confirms implementation. Present-day provider acceptance still needs independent verification. Test all redemption outcomes on loopback. Live login consent does not authorize credit consumption. See [verification](../verification.md) and [native authorization](02-native-authorization.md).
