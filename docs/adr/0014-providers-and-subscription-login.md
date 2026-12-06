# Offer Anthropic, OpenAI and OpenCode Free natively, with a warning for Claude subscription login

Accepted 2026-12-06 under owner delegation, as an owner ruling. Source: D12, relayed by the orchestrator on 2026-12-06 and revised the same day. It answers the live-proof blocker under "To open M2" in the [wave 1](../../.scratch/full-product/waves/w1.md#to-open-m2) and [wave 2](../../.scratch/full-product/waves/w2.md#to-open-m2) reports. Kind: deliberate difference that extends the multi-provider exception of [ADR 0001](0001-parity-contract.md).

The [design](../../plans/001-product-design.md#routing-access-and-consent) made API-key login for Anthropic and OpenAI the first live integration and admitted account flows only through authorized, functioning integrations. Live proof (P08, P09, P11 and P12) waited for authorized Anthropic and OpenAI accounts. The reference agent pi warns when Anthropic subscription auth is active (`ANTHROPIC_SUBSCRIPTION_AUTH_WARNING` in `packages/coding-agent/src/modes/interactive/interactive-mode.ts`): third-party usage draws from extra usage and is billed per token, and the warning can be disabled in settings.

**Providers.** Everything runs natively in the single Ryuzi executable, with no external adapter process.

- Anthropic: API key, or Claude subscription OAuth.
- OpenAI: API key, or ChatGPT/Codex subscription OAuth. Ryuzi implements the ChatGPT sign-in and the Codex/ChatGPT backend protocol itself in Rust. It does not depend on Codex CLI, a local proxy or router (such as 9router or OmniRoute), or any external runtime.
- OpenCode Free: no login. Ryuzi uses the public free lane at `https://opencode.ai/zen/v1` with `Authorization: Bearer public`. The catalog comes from `GET /zen/v1/models`, filtered to free models. Each model is routed to the Anthropic Messages or OpenAI-compatible adapter that its endpoint format requires. Ryuzi identifies itself with its own User-Agent; client headers required by the lane are allowed and must be documented.

**Subscription login.**

- Both subscription methods are supported login methods. Neither is blocked.
- Claude subscription OAuth shows a warning, following pi's pattern. The owner accepts the risk. The warning appears at login, and once per Session when a Claude-subscription model becomes active. It states that the Provider's terms may not allow consumer-subscription credentials in third-party apps and that the account may be restricted, and that third-party usage may be billed per token as extra usage rather than against plan limits. It can be turned off in settings and never blocks.
- ChatGPT/Codex login shows no terms warning. The owner states that OpenAI has no rule against third-party use.
- The login flows are Ryuzi's own. Ryuzi never reads, copies or refreshes the credentials stored by Claude Code or Codex CLI (`~/.claude/.credentials.json`, `~/.codex/auth.json`).

**Live testing.**

- Subscription Providers are tested only to "login succeeds and one prompt gets a reply".
- All other live end-to-end proof at seam S6 uses OpenCode Free: each adapter through a free model of matching format.
- The cross-provider consent route combines OpenCode Free with one subscription Provider, under the same limit.

Rationale: the owner accepts the Claude subscription risk, and the warning keeps the user informed of it. Refreshing a shared refresh token would sign the user out of the other app, and ADR 0001 requires independence. Native adapters keep the design's single executable. OpenCode Free gives live proof without spending a subscription.

## Consequences

- pi warns only for Anthropic, only about extra usage, and once per process. Ryuzi adds the terms risk and counts once per Session.
- The ChatGPT/Codex subscription uses the Codex/ChatGPT backend protocol, an adapter separate from the OpenAI API-key adapter.
- **Unverified: the OpenCode Free lane.** No request to it was made. A local third-party router (`reference/9router`, `open-sse/executors/opencode.js`) records that free requests moved to `https://opencode.ai/inference/v1` and that `/zen/v1` now answers them with 403 `FreeTierError`. It also records that the lane rejects non-streaming free requests and any User-Agent not in OpenCode CLI's form, and expects tool definitions shaped like OpenCode's. The catalog stays at `/zen/v1/models`, and some models use a third format, the OpenAI Responses API. The first S6 run settles the path and the required headers, and the adapter's documentation records them. If the lane refuses Ryuzi's own User-Agent, the owner decides how to proceed.
- A free model whose endpoint format has no Ryuzi adapter is not offered.
- OpenCode Free follows the same routing and consent rules as any other Provider; needing no credential does not make it the Active Model.
- Saved subscription credentials follow [ADR 0002](0002-user-bound-credentials.md); environment credentials follow [ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md).
- The [multi-provider scenario](../../.scratch/multi-provider-chat/spec.md), the S6 wording of the [acceptance spec](../../.scratch/full-product/spec.md#testing-decisions-acceptance-seams), and P08, P09, P11 and P12 follow this decision.
