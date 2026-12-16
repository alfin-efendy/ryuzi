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
