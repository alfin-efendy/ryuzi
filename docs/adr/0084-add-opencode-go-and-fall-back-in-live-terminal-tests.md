# 0084. Add OpenCode Go and fall back to it in live terminal tests

- Status: accepted
- Date: 2026-12-20
- Decided by: the owner
- Kind: deliberate difference for Provider access and process for live proof at AS6
- Deviates from reference: yes: Ryuzi offers OpenCode Go as a separate Provider
- Spec: f04/R58; f04/R59; f04/R60; f04/R61; f04/R62; f04/R63; f04/R64; f04/R65; f04/R66; f04/R67; product-parity/D39
- Amends: 0014 (Provider list and subscription login); 0080 (terminal live tests only)
- Amended by: 0102
- Superseded by: none

## Context

From 22:45 on 2026-12-19 to 07:15 on 2026-12-20 OpenCode Free kept refusing live proof with HTTP 429 `FreeUsageLimitError` and a wait of about 3600 seconds. The owner has a paid Go subscription and wants the same scenarios to run when Free refuses them.

## Decision

Add OpenCode Go (`opencode-go`) to [ADR 0014](0014-providers-and-subscription-login.md). Offer two methods from the first visit to `/connect`.

- **OpenCode account.** Allow OAuth 2.0 Device Authorization for this Provider alone. Ryuzi runs the flow itself with the public `client_id` `opencode-cli` used by OpenCode 2.5.1 (`packages/core/src/plugin/provider/opencode.ts:36–52,104–178`). This exception to authorization code with PKCE covers the device and refresh grants. Keep Ryuzi's own name and version on requests. Use the access token for the organization selected at login and the Go access Console advertises. Never fetch or create a key. Refresh under lock and show a missing grant or revoked session. Require a new sign-in after revocation.
- **Personal API key.** Accept a key from OpenCode Console in the existing masked form. Never substitute it for a failed sign-in.

**Subscription terms.** OpenCode documents Go for third-party clients using keys. That does not establish permission to reuse the CLI registration. The owner accepts the terms risk for his account. As for Claude, give a nonblocking warning at login and once per Session when this subscription sign-in becomes active. Explain that third-party use of the registration may restrict the account and that Extra Usage, if already enabled, can incur charges. The warning can be turned off in settings. Leave the key method and the other Providers' warnings unchanged.

Protect each personal key or token pair and its grant metadata in Ryuzi's user-bound DPAPI store. Sign-out removes the selected credential locally. Never read, copy, import or refresh another application's stored credentials, including OpenCode's `auth.json`. Never silently change account, Provider or billing method.

Discover Models at `https://opencode.ai/inference/go/v1/models`. Use the API the Model advertises under `/inference/go`. Without an API declaration use Messages for Claude and Qwen and Chat Completions otherwise. Ryuzi speaks Chat Completions, Responses, Messages and GenerateContent. Google Interactions waits: on 2026-12-20 one Go chat Model recommended it, and that Model also declares GenerateContent. A Model that declares only Interactions is not offered until f04 ticket 39. Follow OpenCode 2.5.1's protocol headers with Ryuzi's own name, version and prose (ADR 0025, ADR 0071, ADR 0079). ADR 0017's Free exception stays with Free. Show key, entitlement and usage refusals and all three Go meters as [F04](../specs/2026-12-18-f04-provider-access-and-models/spec.md#opencode-go) specifies.

Amend [ADR 0080](0080-run-live-proof-on-opencode-free.md) only for `apps/cli/tests/terminal_live.rs`.

1. Start every scenario on OpenCode Free as before. Report each Provider, Model and actual format, including missing format coverage.
2. Only a final Free inference HTTP 429 with error type `FreeUsageLimitError` can start a Go run. Report the refusal and wait. Without a nonblank `RYUZI_LIVE_OPENCODE_GO_KEY` set by the owner, fail there. This variable alone authorizes Go for the lane. Never consult a saved account or another application for it. Never save or print it.
3. Select the cheapest suitable small paid text Model from the current Go catalog. Replay the entire synthetic scenario once in a fresh Session. The switch scenario still needs two distinct Models of the same Provider. Keep the screen and journal assertions. Fail visibly on a missing prerequisite or Go failure.

## Options not chosen

A pinned Model can disappear. A silent switch during a user's Turn could spend a paid allowance and send Conversation History to another Provider without consent.

## Consequences

Only the opted-in test can spend Go allowance this way. Ordinary requests, Combos, the other live tests and the offline cross-Provider consent proof stay unchanged. A successful Go run proves only the Provider and formats it exercised.

## Evidence

The owner reported the repeated Free refusal and chose the fallback on 2026-12-20. At 07:45 the owner added account sign-in alongside the key. The [F04 request contract](../specs/2026-12-18-f04-provider-access-and-models/spec.md#opencode-go) cites the OpenCode source and distinguishes the public catalog observation from authenticated calls.
