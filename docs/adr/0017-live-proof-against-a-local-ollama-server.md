# 0017. Preserve subscription features with native provider protocols

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: process and deliberate difference, a test-process decision for seam S6, plus a product rule that Ryuzi sends only its own client identity; neither is parity.
- Deviates from reference: yes: subscription providers and OpenCode Free send the client identity their backends require
- Spec: f04/R47; product-parity/D39
- Amends: 0014
- Amended by: 0080; 0102
- Superseded by: none

## Context

It amends the Providers and Live testing parts of [ADR 0014](0014-providers-and-subscription-login.md) and settles that ADR's open question about the OpenCode Free lane.

ADR 0014 made OpenCode Free the lane for live end-to-end proof at S6 and left one question open: if the lane refused Ryuzi's own User-Agent, the owner would decide how to proceed. On 2026-12-06 the orchestrator measured that OpenCode Free lists 110 models but refuses chat from clients other than OpenCode, with 429 `FreeUsageLimitError` ("Free models work in OpenCode"). That measurement was not repeated at integration, because the probe rules allow no network beyond loopback. A local third-party router corroborates the refusal: it records that the free lane answers 429 `FreeUsageLimitError` unless a request carries OpenCode's own tool definitions, a system-prompt marker and the TLS fingerprint of the OpenCode CLI (`reference/9router`, `open-sse/utils/opencodeFingerprint.js` and `open-sse/services/opencodeTlsClient.js`).

## Decision

### Amendment of 2026-12-12

The owner requires parity with legacy Ryuzi. This amendment supersedes the blanket exclusion of shared protocol fields and the restriction on when subscription checks may run. Keep Ollama for repeatable streaming tests.

- Implement Claude subscription OAuth, Codex plan usage and confirmed reset redemption as separate native capabilities. Keep direct ChatGPT access alongside Codex. The migration checks apply even when a build lacks provider enrollment.
- Match protocol fields, request formats, capability negotiation and error handling. Shared fields may describe the protocol. Use the client identity, scopes and audience granted to Ryuzi. Never import sessions or use credentials issued to another application.
- Preserve ADR 0014's nonblocking Claude warning. A missing grant must be visible and must never trigger a different billing method.
- Allow owner-assisted live checks during development. Verify login, inference, quota and redemption separately. Login does not authorize spending a reset. A browser link or API request limit cannot satisfy a subscription operation.

### Amendment of 2026-12-12 (owner instruction: subscription client identity)

The owner directs that the paid Claude and Codex subscriptions work in Ryuzi, as they did in legacy Ryuzi. This supersedes, for the Claude subscription, registered Codex, and Antigravity providers only, the sentence above requiring "the client identity, scopes and audience granted to Ryuzi" and prohibiting use of credentials issued to another application, and the original blanket own-identity rule as applied to those providers.

- Ryuzi may use the public subscription OAuth client registration, scopes, and authorize/token endpoints those backends issue to their first-party clients (Claude Code for Claude subscription, Codex for the registered Codex provider, the Antigravity desktop client for Antigravity), and the protocol fields and client-identification headers those backends require to recognize a subscription grant, as legacy Ryuzi, 9router, and OmniRoute do. Antigravity likewise shows a nonblocking warning at login and once per Session, and its credentials stay Ryuzi's own PKCE grants in the DPAPI store (project discovery at sign-in is persisted into the grant); a successful Google identity check alone never enables dispatch without the inference grant.
- Ryuzi still performs its own authorization-code + PKCE login, validates the returned grant, stores tokens only in the DPAPI-protected credential store, and refreshes them under lock. It never reads, imports, copies, or refreshes tokens stored by Claude Code or Codex CLI (`~/.claude/.credentials.json`, `~/.codex/auth.json`), and it never falls back silently to an API key or another billing method when a subscription grant is missing or expired.
- The direct ChatGPT (SIWC) path remains a separate provider kind, unchanged. The OpenCode Free rules and the local Ollama live-proof lane below are unchanged.
- ADR 0014's nonblocking Claude subscription warning still applies at login and once per Session, and a missing grant stays visible.

### Amendment of 2026-12-13 (owner instruction: OpenCode Free lane fingerprint)

The owner directs that OpenCode Free work in Ryuzi, sending the client fingerprint its free lane requires. This supersedes the original blanket own-identity rule above for the OpenCode Free lane only; every other provider is unchanged, and live proof at S6 still uses the local Ollama server.

- The free lane answers 429 `FreeUsageLimitError` — the same shape as a genuine usage-limit refusal — unless a request carries all of: the OpenCode v2 CLI identity (User-Agent `opencode/latest/2.0.26/cli`, `Bearer public`, and the canonical `x-opencode-session` family minted by Ryuzi, one stable session per process), OpenCode's own `read` and `shell` tool definitions verbatim plus the `<env>` system marker, and a TLS/HTTP2 handshake matching the CLI's BoringSSL ClientHello cipher list. A plain SChannel or OpenSSL handshake, and a BoringSSL handshake without the full fingerprint, are refused. Reference: `reference/9router` (`open-sse/executors/opencode.js`, `open-sse/utils/opencodeFingerprint.js`, `open-sse/services/opencodeTlsClient.js`), re-measured live against the lane on 2026-12-13.
- Ryuzi's own tools keep their own descriptions and schemas. Two of them — `Read` (its schema wants `file_path`) and `Edit` (with `old_string`/`new_string`) — are refused under their own names, so on this lane only they travel as `ReadFile`/`EditFile`, and calls to those aliases are restored to Ryuzi's names before execution or recording. The appended `read`/`shell` definitions are placeholders the system prompt tells the model not to call.
- Inference moved from `/zen/v1` to `/inference/v1` (OpenCode v2); the catalog stays at `GET /zen/v1/models`. No credential is involved beyond the lane's public `Bearer public`, and no other client's tokens or sessions are read or imported.
- A refusal that names `FreeUsageLimitError` or `FreeTierError` is an explicit service restriction: it is never retried and never falls a Combo over to another account, and the wait the lane reports is shown to the user. The gate's own 429s wear the same name, which is why the fingerprint above is required for any free-lane request to be answered at all.
- The user settings file's `zenProxies` list names proxy endpoints the lane may rotate through: the direct connection (or the environment's proxy) is tried first, then the configured endpoints in random order. A quota or gate refusal retires that egress for the reported wait and the same request is answered through the next one; proxies sharing an egress block share its allowance. With nothing configured the lane behaves as before. Ryuzi ships no proxies of its own.

### Original decision before the amendment

- Ryuzi sends only its own client identity. It sends none of another client's User-Agent, headers, tool definitions, prompt markers or TLS fingerprint.
- Live proof at S6 uses the local Ollama server: the Anthropic Messages adapter through `/v1/messages` and the OpenAI-compatible adapter through `/v1/chat/completions`, each with its Provider's base URL set to the local server.
- The live three-prompt route runs on the same server: the Anthropic Provider receives the first two prompts, and the OpenAI Provider receives the third, with the history, after consent.
- Subscription logins are tested only by the orchestrator at the end of the parity work: login succeeds and one prompt gets a reply.
- OpenCode remains an ordinary Provider option. Ryuzi sends it its own identity and does not work around a refusal.

Rationale: using another client's free allowance under that client's identity would misrepresent Ryuzi to the service, and the gate it would have to match keeps changing. A local server gives repeatable live proof with no account, no cost and no traffic beyond loopback.

## Options not chosen

None recorded.

## Consequences

- ADR 0014's allowance for "client headers required by the lane" and its Live testing bullets are replaced by this decision. Its other rules (Providers, subscription login, the Claude subscription warning) stand.
- Ollama's compatibility endpoints are not Anthropic's or OpenAI's services. Live proof against them shows that each adapter streams and routes against a real server speaking its format, not that a hosted Provider accepts Ryuzi's requests. The orchestrator's end-of-parity subscription checks cover that limit.
- Tests use the container as they find it and never stop, remove or reconfigure it.
- The Anthropic reply work, the OpenAI reply work and the live route work follow this decision; the live route work no longer needs a subscription account or network access to OpenCode. The account sign-in work's live checks stay at login plus one reply and run at the end. The multi-provider scenario and the S6 wording of the acceptance spec follow it too.

## Evidence

Source: D15, relayed by the orchestrator on 2026-12-07.

A local Ollama server runs in the Docker container `ryuzi-ollama`: Ollama 0.40.21 at `http://127.0.0.1:11434`, with the model `qwen3:0.6b`. On 2026-12-07 one request to `/v1/messages`, with thinking disabled, and one to `/v1/chat/completions`, with `reasoning_effort` `none`, each answered 200 with a text reply.
