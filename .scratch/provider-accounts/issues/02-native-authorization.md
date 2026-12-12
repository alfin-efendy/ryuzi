# Native authorization for provider accounts

Status: needs-info
Milestone: P12
Blocked by: Ryuzi client enrollment and supported inference grants for Claude and Antigravity
Integrated: pending

## Acceptance

- Use a distinct authorization for each account. Validate callback state, PKCE, identity and plan access before saving it.
- Demonstrate one successful response for each eligible method. Exercise refresh, removal and cancellation without recording secrets.

## Comments

The ChatGPT route uses OpenAI's public registration flow. The live trial returned a completed response. See [verification](../verification.md). Login to another client does not provide Ryuzi with an inference grant.
