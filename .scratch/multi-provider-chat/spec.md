# Multi-provider chat

A user can continue one Session with Anthropic or OpenAI and see responses as they stream. Connecting a Provider grants access; choosing an Active Model determines where the next prompt goes.

## Login and model selection

- `/login` offers supported authentication methods; `/login <provider>` opens the matching flow. The Providers and methods are those of [ADR 0014](../../docs/adr/0014-providers-and-subscription-login.md): Anthropic by API key or Claude subscription, OpenAI by API key or ChatGPT/Codex subscription, and OpenCode Free with no login, to which Ryuzi sends only its own identity ([ADR 0017](../../docs/adr/0017-live-proof-against-a-local-ollama-server.md)). Claude subscription login shows the ADR's warning. Login may authenticate and fetch a catalog, but never sends Conversation History.
- Login preserves a usable Active Model. Only a Session with empty history and no Active Model may adopt an available Default Model; if none is available, offer `/model`. A launch-configured Model without access stays after a login if the Provider just logged in to serves it; otherwise, in an empty Session, that Provider's Default Model replaces it, with one notice naming both Models ([ADR 0036](../../docs/adr/0036-one-model-resolver-for-print-and-interactive-modes.md)). If access is lost or a selected Model is confirmed unavailable, clear that selection, not the history. A subsequent login with existing history leaves the Model unset; direct the user to `/model`. A bare `/logout` disconnects the active Provider only and names it ([ADR 0035](../../docs/adr/0035-log-out-of-the-active-provider-only.md)).
- `/model` lists provider-qualified choices. One resolver serves print and interactive modes ([ADR 0036](../../docs/adr/0036-one-model-resolver-for-print-and-interactive-modes.md)): a bare ID resolves to the active Provider if it serves the ID, else to the single connected Provider that serves it. A bare ID that several connected Providers serve, and no active Provider serves, is ambiguous: report the choices without changing the route or sending anything. If only Providers without access list it, name them and say how to connect. The `--model <provider-id>::<model-id>` qualifier identifies the Provider; only the unmodified model ID goes on the wire. See the [selection rules](../../plans/001-product-design.md#routing-access-and-consent).
- If history exists and the chosen Provider is different or no usable destination is known, ask before selecting it. Cancel keeps the old Model or no selection. Confirm sets the new Model but sends nothing until the next explicitly submitted user prompt. An empty Session or a change within the same active Provider needs no new consent; it cannot clear an outstanding first-prompt restriction.
- Enforce that restriction at dispatch for every request carrying Session content, including derived summaries. Neither `/compact`, automatic suggestions, fallback nor a subtask is a user prompt. A helper cannot send history early or to a different Provider without a separately authorized change.

## Acceptance scenario

Run the following in one Session. Count **chat requests**, not authentication or catalog requests.

| Action | Expected result |
| --- | --- |
| Log in to Anthropic with an available Default Model. | That Model is active; no chat request. |
| Submit the first prompt. | Only Anthropic receives it; its streamed answer becomes one reply. |
| Run `/login openai`, then submit a second prompt. | Login sends no conversation. Only Anthropic receives the second prompt. |
| Choose an OpenAI Model with `/model`, then cancel. | The confirmation names OpenAI and the history to be shared. The Anthropic Model stays active; neither Provider receives a chat request. |
| Choose the OpenAI Model again and confirm. | The OpenAI Model becomes active. No chat request yet. |
| Submit a third prompt. | Only OpenAI receives the two prior exchanges in order and the new prompt once. Its response is visible before the stream completes. Credential entry, slash commands, and confirmation input are absent from the conversation payload. |

## Verification and scope

- **Offline (M2, after M1):** drive the terminal and headless paths with two recording Provider adapters. Assert destination, exact model ID, payload and intermediate stream state; test an unavailable selection, an ambiguous ID and auxiliary requests before the first prompt. Simulate helper intents at the dispatch seam rather than implementing later features in this slice. See [ticket 01](issues/01-offline-provider-routing.md).
- **Live:** verify the route separately with a non-sensitive test conversation, as [ADR 0017](../../docs/adr/0017-live-proof-against-a-local-ollama-server.md) amends [ADR 0014](../../docs/adr/0014-providers-and-subscription-login.md). Both Providers point at the local Ollama server: Anthropic, through the Messages adapter at `/v1/messages`, receives the first two prompts; OpenAI, through the OpenAI-compatible adapter at `/v1/chat/completions`, receives the third prompt with the history after consent. The run uses the S2 terminal, which is conhost until P50 ([ADR 0001](../../docs/adr/0001-parity-contract.md)). Subscription logins are checked separately by the orchestrator at the end, only until login succeeds and one prompt gets a reply. Verify Windows credential storage against the [credential decision](../../docs/adr/0002-user-bound-credentials.md); a simulated login is not evidence of live authentication or secure persistence.
- This slice covers text chat, API-key login and subscription login to the limit above. Tool execution and full terminal parity are not established by passing this scenario. The [parity contract](../../docs/adr/0001-parity-contract.md) still applies to the broader rewrite.
