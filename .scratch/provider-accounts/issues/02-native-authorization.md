# Native authorization for provider accounts

Status: needs-info
Milestone: P12
Blocked by: Refresh after expiry not yet exercised live for any subscription
Integrated: pending

## Acceptance

- Use a distinct authorization for each account. Validate callback state, PKCE, identity and plan access before saving it.
- Demonstrate one successful response for each eligible method. Exercise refresh, removal and cancellation without recording secrets.

## Comments

The ChatGPT route uses OpenAI's public registration flow. The live trial returned a completed response. See [verification](../verification.md). Login to another client does not provide Ryuzi with an inference grant.

2026-12-13: Claude subscription, registered Codex, and Antigravity all sign in through Ryuzi's own PKCE flows (ADR 0017 owner amendment, extended to Antigravity) and were live-proven on the owner's subscribed accounts (sign-in, listing, replies, tool calls, quota reads). The direct ChatGPT SIWC route was removed after the Codex proof. Remaining: exercise refresh after a token actually expires, and reconnect/revocation paths live.
