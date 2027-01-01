# 0014. Offer Anthropic, OpenAI and OpenCode Free natively, with a warning for Claude subscription login

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference that extends the multi-provider exception of [ADR 0001](0001-parity-contract.md).
- Deviates from reference: yes: Ryuzi offers Anthropic, OpenAI and OpenCode Free natively, with a warning for Claude subscription login
- Spec: f04/R1; f04/R2; f04/R3; f04/R45; f04/R47; f11/R52; product-parity/D39
- Amends: none
- Amended by: 0017; 0035; 0084; 0104
- Superseded by: none

## Context

This decision answers the live-proof blocker under "To open M2" in the wave 1 and wave 2 reports.

Amended on 2026-12-07 by [ADR 0017](0017-live-proof-against-a-local-ollama-server.md), which replaces the live-proof lane and the client-header allowance for OpenCode.

The [design](../specs/2026-12-17-product-parity/spec.md#routing-access-and-consent) made API-key login for Anthropic and OpenAI the first live integration and admitted account flows only through authorized, functioning integrations. Live proof (the Anthropic reply, OpenAI reply, live route and account sign-in work) waited for authorized Anthropic and OpenAI accounts. The reference agent pi warns when Anthropic subscription auth is active (`ANTHROPIC_SUBSCRIPTION_AUTH_WARNING` in `packages/coding-agent/src/modes/interactive/interactive-mode.ts`): third-party usage draws from extra usage and is billed per token, and the warning can be disabled in settings.

## Decision

**Providers.** Everything runs natively in the single Ryuzi executable, with no external adapter process.

- Anthropic: API key, or Claude subscription OAuth.
- OpenAI: API key, or ChatGPT/Codex subscription OAuth. Ryuzi implements the ChatGPT sign-in and the Codex/ChatGPT backend protocol itself in Rust. It does not depend on Codex CLI, a local proxy or router (such as 9router or OmniRoute), or any external runtime.
- OpenCode Free: no login. Ryuzi uses the public free lane at `https://opencode.ai/zen/v1` with `Authorization: Bearer public`. The catalog comes from `GET /zen/v1/models`, filtered to free models. Each model is routed to the Anthropic Messages or OpenAI-compatible adapter that its endpoint format requires. Ryuzi identifies itself with its own User-Agent. (Amended by ADR 0017; see its 2026-12-12 and 2026-12-13 amendments for the subscription and OpenCode Free identity rules.)

**Subscription login.**

- Both subscription methods are supported login methods. Neither is blocked.
- Claude subscription OAuth shows a warning, following pi's pattern. The owner accepts the risk. The warning appears at login, and once per Session when a Claude-subscription model becomes active. It states that the Provider's terms may not allow consumer-subscription credentials in third-party apps and that the account may be restricted, and that third-party usage may be billed per token as extra usage rather than against plan limits. It can be turned off in settings and never blocks.
- ChatGPT/Codex login shows no terms warning. The owner states that OpenAI has no rule against third-party use.
- The login flows are Ryuzi's own. Ryuzi never reads, copies or refreshes the credentials stored by Claude Code or Codex CLI (`~/.claude/.credentials.json`, `~/.codex/auth.json`).

**Live testing** (as amended by ADR 0017).

- Subscription Providers are tested only to "login succeeds and one prompt gets a reply", by the orchestrator at the end of the parity work.
- All other live end-to-end proof at seam S6 uses a local Ollama server, each adapter through its compatibility endpoint. This replaces OpenCode Free.
- The cross-provider consent route runs on the same local server, with the Anthropic and OpenAI Providers each pointed at it through their own adapter.

Rationale: the owner accepts the Claude subscription risk, and the warning keeps the user informed of it. Refreshing a shared refresh token would sign the user out of the other app, and ADR 0001 requires independence. Native adapters keep the design's single executable. Live proof needs no subscription: OpenCode Free was the first choice, and ADR 0017 replaces it with a local server.

## Options not chosen

None recorded.

## Consequences

- pi warns only for Anthropic, only about extra usage, and once per process. Ryuzi adds the terms risk and counts once per Session.
- The ChatGPT/Codex subscription uses the Codex/ChatGPT backend protocol, an adapter separate from the OpenAI API-key adapter.
- **The OpenCode Free lane, settled by ADR 0017.** On 2026-12-06 the orchestrator measured that it refuses chat from clients other than OpenCode, and ADR 0017 records how Ryuzi proceeds. When this decision was accepted, no request to it had been made. A local third-party router (`reference/9router`, `open-sse/executors/opencode.js`) records that free requests moved to `https://opencode.ai/inference/v1` and that `/zen/v1` now answers them with 403 `FreeTierError`. It also records that the lane rejects non-streaming free requests and any User-Agent not in OpenCode CLI's form, and expects tool definitions shaped like OpenCode's. The catalog stays at `/zen/v1/models`, and some models use a third format, the OpenAI Responses API. The first S6 run settles the path and the required headers, and the adapter's documentation records them. If the lane refuses Ryuzi's own User-Agent, the owner decides how to proceed. (Amended 2026-12-13 by ADR 0017: the owner directed that the lane send the CLI fingerprint it requires — identity headers, its `read`/`shell` tool definitions and `<env>` marker, and a TLS handshake in the CLI's shape — after re-measurement showed every free request answered 429 without them.)
- A free model whose endpoint format has no Ryuzi adapter is not offered.
- OpenCode Free follows the same routing and consent rules as any other Provider; needing no credential does not make it the Active Model.
- Saved subscription credentials follow [ADR 0002](0002-user-bound-credentials.md); environment credentials follow [ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md).
- The multi-provider scenario, the S6 wording of the acceptance spec, and the Anthropic reply, OpenAI reply, live route and account sign-in work follow this decision as amended by ADR 0017.
- Owner edit, 2026-12-08: [ADR 0035](0035-log-out-of-the-active-provider-only.md) (D32) extends this exception to logout. With no argument, `/logout` and `ryuzi auth logout` disconnect the active Provider only and name it, and a Provider ID argument disconnects that Provider instead.

## Evidence

Source: D12, relayed by the orchestrator on 2026-12-06 and revised the same day.
