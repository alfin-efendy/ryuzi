# P12: Connect using an eligible account method

ID: P12

Status: ready-for-human

Milestone: M2

Families: F04

Seams: S3, S6

Requires gates: D0, M1

Predecessors: P07

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P07: Save, reload and disconnect one Provider](21-save-reload-and-disconnect-one-provider.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per method, complete or cancel a challenge, inspect status, expire/refresh and disconnect. Differentiate local logout from remote revocation; never advertise unsupported access as working.
- [ ] Subscription methods ([ADR 0014](../../../docs/adr/0014-providers-and-subscription-login.md)): Claude subscription OAuth, and ChatGPT/Codex subscription OAuth with Ryuzi's own sign-in and backend protocol in the executable. Claude subscription login shows the ADR's warning at login and once per Session, can turn it off in settings and never blocks; ChatGPT/Codex login shows no terms warning. Never read, copy or refresh the credentials stored by Claude Code or Codex CLI. The [Provider verification](../../provider-accounts/verification.md) records both live subscription sign-ins, listings and replies. Live refresh after expiry and remote revocation remain open. Live checks for this entry stop at "login succeeds and one prompt gets a reply" and are run by the orchestrator at the end of the parity work ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md)).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C04](04-characterize-provider-access-and-selection.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P07](21-save-reload-and-disconnect-one-provider.md); authorized method and test account (one per subscription method).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, built ([ADR 0061](../../../docs/adr/0061-open-provider-access-and-model-selection-from-two-commands.md)): `/connect` and `/login` open one Provider panel (Providers with their state, methods with the subscription first and the API key last, label, masked key or browser wait); a finished sign-in is in use at once for the Session and becomes the Provider default only when there was none; with a conversation under way the history question comes first with No focused. `/setup` and `/test` are removed from the shell; `ryuzi auth setup|login|test` are unchanged.
- 2026-12-16, Claude subscription sign-in: the sign-in, refresh and logout follow the first-party client's shape (static reading of `src/adapters/output/enrollment.rs`). The sign-in opens `https://claude.com/cai/oauth/authorize` with eight scopes, from `org:create_api_key` to `user:privacy_consents:write`, and exchanges the code at `https://platform.claude.com/v1/oauth/token` with the Model requests' User-Agent; a refresh asks again for the grant's stored scope and, refused as `invalid_scope`, once more without it. A logout of a Claude subscription account revokes its token at the Provider, waiting at most five seconds, before it removes the account; when the revoke fails the account is still removed and the failure is shown with "The account is removed from this computer." `ryuzi auth login anthropic --method oauth --no-browser` prints the address, sends the browser to the Provider's own code page and reads the pasted `code#state`, whose state must match; the shell does not offer this path. A Claude subscription request answered 401 gets exactly one refresh and one resend, in a Combo and outside one, and a 401 that remains after it refuses the account ([ADR 0062](../../../docs/adr/0062-pass-over-a-refused-account-and-remember-a-confirmed-limit-in-a-combo.md)). Open: a new sign-in with the wider scope list has not been tried live.

- 2026-12-16, ChatGPT subscription adapter: a request's `session-id`, `thread-id` and `x-client-request-id` come from the Ryuzi Session and the ChatGPT account, no longer from the first message, and a request without a Session gets a random identity; the turn state is kept per Session, account and revision. A 401 gets one recovery: a refresh under the store's lock and one resend, and the retry engine does not retry the 401 itself; a 401 that remains after the recovery refuses the account whatever its body says. Since the batch's last commit a 401 right after a refresh made for the same request is final, one refresh and one request, as on the Claude and Antigravity paths. A 401 that is a service restriction (error code `FreeUsageLimitError` or `FreeTierError`) gets no refresh and no resend, whether or not the key was just refreshed, and is not a refusal of the account: the answer itself is not marked as a refused account, also when its error type alone would refuse one (`authentication_error`) (offline test `a_codex_401_service_restriction_gets_no_recovery`). A 429 that names `usage_limit_reached` is not retried. Open: the limit headers of successful replies are not stored yet, only `x-codex-turn-state` is; the sign-in requests have not been brought to the first-party client's shape, though the token requests now carry the changed Codex User-Agent with the system version and terminal (static reading of `src/adapters/output/openai.rs`).

### ChatGPT subscription adapter, amended 2026-12-17

These five points amend the entry of 2026-12-16 (static reading, not measured). Where the code gives no comparison with the first-party client's source, the basis is marked below.

- **Send the ChatGPT subscription's session identifiers from the Session.** The Session UUID supplies `session-id`, `thread-id`, `x-client-request-id` and `prompt_cache_key`. Ryuzi derives helper and sub-agent UUIDs from the parent and the role or agent ID. Without a Session it generates a UUID. The grant supplies `chatgpt-account-id` separately. Turn metadata includes the installation ID, window (`SESSION:0`), Session and thread IDs, Turn ID and start. The first nonempty `x-codex-turn-state` on a 200 stays through retries and tool steps of that Turn. An interrupt or a change of account, revision or Model clears it. Session and child identities are Ryuzi's own choice. For the request fields, basis not recorded.
- **End a silent ChatGPT subscription stream after its idle limit.** After the response headers, each socket read restarts the 300-second idle wait. Expiry or a close before `response.completed` is a stream error, even with `[DONE]` alone. After content the step stops. Before content Ryuzi counts retry notices per budget, with four retries for request failures before a 200 and five for stream failures after a 200. One initial request plus both budgets gives at most 10 Model requests per step at one destination. One recovery after a 401 starts both counts again and doubles the bound to **20**. A tool step or separate follow-up starts its own count. For these limits, basis not recorded.
- **Keep the context window, capabilities and order the ChatGPT subscription's model list gives, per account.** The Model picker uses the account's visible list in ascending priority, keeping list order for ties and putting missing priorities last. It offers the listed effort levels. Ryuzi also keeps image input, parallel tool calls, reasoning summaries, the summary parameter and Responses Lite flags. They have no separate picker rows. `/context` shows the estimated total against `context_window` (otherwise `max_context_window`) and free space when known. It shows the maximum output separately when supplied. The per-account picker and display are Ryuzi's own choice. For the catalog fields, basis not recorded.
- **Refresh the ChatGPT subscription's grant five minutes ahead.** Ryuzi uses the access token's `exp`, then the saved expiry, otherwise refreshes at once. Even after proactive refresh, a 401 before content permits one recovery unless interrupted or explicitly restricted. Under lock Ryuzi uses a concurrently rotated token or refreshes the rejected one. A second such 401 refuses the account. A refresh 401 or a 400 naming `invalid_grant`, `refresh_token_expired`, `refresh_token_reused` or `refresh_token_invalidated` calls for sign-in again. Transient failures do not. For these rules, basis not recorded. Ryuzi's own safeguards include “Let Esc end a ChatGPT subscription refresh” and “Show only a known code of a failed ChatGPT subscription exchange”. Esc ends a lock or network wait. Only a completed rotation for the same account and client can replace an unchanged saved grant. Failure never deletes it. Only the HTTP status and a code from a fixed list may appear from the answer. Blank codes are skipped.
- **Keep the ChatGPT subscription's additional limits and credits from its usage answer.** Alongside the default pair, Ryuzi keeps code review and named additional limits, their primary and secondary windows (percentage used, length and reset), exhaustion, and any metered feature and normal Model slug on a named limit. Ordinary credits carry `has_credits`, `unlimited` and a finite numeric balance string when supplied. Reset credits are separate. For the fields, basis not recorded. Keeping the last good rows as stale text after a failed read is Ryuzi's own choice.
