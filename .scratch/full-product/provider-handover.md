# Provider work: handover to the owner

Written 2026-12-12 against `main` at `41ff279`, which has wave 9 integrated (`0337d40`). From this date the owner does the provider work by hand, and the parity waves do not schedule it.

The facts come from a read of the merged code, the tickets, the ADRs and the [wave 9 report](waves/w9.md). References name a file and a symbol, because line numbers move.

## What you take over

All work that faces a model provider:

- the transport (TLS, proxies, redirects);
- the Anthropic and OpenAI-compatible adapters;
- model catalogs and model selection;
- credentials and sign-in: API keys, the Claude subscription, ChatGPT/Codex;
- the print options that depend on a Provider (`--fallback-model`, `--effort`, `--max-budget-usd`, `--max-turns`, `--betas`);
- the live proofs.

By ticket:

| Ticket | File | State on `main` |
| --- | --- | --- |
| P06 | `.scratch/multi-provider-chat/issues/01-offline-provider-routing.md` | Delivered and verified. Records to settle (D52). |
| P07 | `issues/21-save-reload-and-disconnect-one-provider.md` | API keys and the bare logout are delivered. Effort and the session-only choice wait on D46. |
| P08 | `issues/22-stream-an-anthropic-reply.md` | Delivered. Two Delivery boxes wait on P10's cancel of a second request. |
| P09 | `issues/23-stream-an-openai-reply.md` | Text replies only. See "Bring the OpenAI adapter level". |
| P10 | `issues/24-bound-and-interrupt-a-turn.md` | The Anthropic retry engine is delivered. The rest is open; see the note below. |
| P11 | `issues/25-prove-the-live-three-prompt-route.md` | Not started. |
| P12 | `issues/26-connect-using-an-eligible-account-method.md` | Not started. |

The waves keep everything else: tools, permissions, Sessions, context, the terminal interface, extensions and MCP.

**P10 is the one ticket that is not all provider work.** Its open parts are:

- provider work: ADR 0034's four print options, the OpenAI retries and the Winsock case (D49);
- Turn control in the shell and in print mode: interrupts after reply content has streamed, queued prompts, `/login` and `/logout` held during a Turn, and a Ctrl+C that is sometimes lost during a retry wait.

P13's next cycle (Esc during a held stream) waits on the interrupts. Until you say otherwise the waves leave all of P10 alone. Recommended: give the Turn-control parts back to the waves and keep the provider parts.

## What works today

| Capability | Anthropic adapter | OpenAI-compatible adapter |
| --- | --- | --- |
| Endpoint | `POST {base}/v1/messages` | `POST {base}/chat/completions` (the base includes `/v1`) |
| Reachable servers | `http://` only | `http://` only |
| Streamed text | Yes | Yes (`delta.content` of choice 0) |
| Tool calls | Yes | No: tools are not sent, and `tool_calls` is not parsed |
| System prompt and context | Yes (ADR 0044) | No: only the Model and text messages are sent |
| Thinking | Deltas are parsed; the request sends `thinking: disabled` | Not parsed; the request sends `reasoning_effort: "none"` |
| Usage | Yes | Yes |
| Retries before content (ADR 0009) | Yes | No: one request |
| Follow-up for an empty reply (ADR 0039) | Yes | No |
| Interrupt | Yes | Yes |
| `stream-json` output | Yes | Refused: the adapter reports no events |
| Model catalog | None: any ID is accepted, and there is no Default Model | None: a Model must be written `openai::<id>` |
| Error displays | The comparator's | The status and `error.message` only |

**Neither adapter can reach a hosted API yet.** `src/adapters/output/http.rs` is an HTTP/1.1 client over plain TCP, `Endpoint::parse` accepts only `http://`, and `Cargo.toml` has no TLS crate. Both default base URLs are `https://`. So today Ryuzi talks only to the mock provider and to the local Ollama server.

Sign-in today is by API key only:

- A saved key is protected with DPAPI for the current Windows user and kept in `credentials.json` in the data directory (ADR 0002). There is no plaintext fallback.
- An environment key wins over a saved key and is never saved.
- The interactive launch registers both Providers. It offers only `ANTHROPIC_API_KEY` from the environment, through an approval dialog.
- Print mode uses environment keys only, read from the project settings' `env` before the process environment. It has the OpenAI Provider only when `OPENAI_API_KEY` is set, and it never reads a saved key.
- `auth status` and `auth logout` use both environment keys without asking, over the saved keys.
- Commands: `auth status`, `auth logout [provider]`, `/login`, `/login <provider>`, `/logout` and `/model <selector>`.
- Not built: `auth login`, `setup-token`, bare `/model`, and every OAuth flow.

## The work, in a suggested order

### 1. TLS in the HTTP client

Everything hosted waits for this. It needs:

- a TLS crate, chosen in an ADR (the project adds a dependency only when the behavior needs it);
- the certificate roots to trust;
- `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` handling, matched to the comparator where `fixtures/print/` measures a connection failure;
- redirects, if a Provider needs them.

Print mode refuses a Provider that has a key and a base URL this build cannot reach, with `ryuzi: unsupported invocation` (the `unsupported` closure in `src/main.rs`). That check changes with this work.

### 2. P11: the live three-prompt proof

It needs no new code if it runs over `http://`. The ticket asks for the scenario of `.scratch/multi-provider-chat/spec.md`, run live in the terminal, with streaming and the recipients observed:

1. Prompts 1 and 2 go to the Anthropic adapter (`/v1/messages`).
2. Prompt 3 goes to the OpenAI adapter (`/v1/chat/completions`) with the history, after consent.

The ticket says: "Offline transport success is not a substitute." No subscription account is needed. ADR 0017 names the local Ollama server: the container `ryuzi-ollama` at `http://127.0.0.1:11434`, with the model `qwen3:0.6b`. Three facts from the code shape the run:

- The Anthropic catalog has no Default Model, so configure one, for example with `ANTHROPIC_MODEL`.
- The OpenAI key must be saved through `/login openai`, because the interactive launch does not read `OPENAI_API_KEY`.
- The OpenAI Model must be named `openai::<id>`.

### 3. Bring the OpenAI adapter level with the Anthropic one

In `src/adapters/output/openai.rs`:

- send tools, the system context and the tool history; parse `tool_calls` and reasoning;
- report events, so that `stream-json` works with an OpenAI Model;
- use the retry engine in `src/application/retry.rs` (today only `anthropic.rs` calls `retry::send`), and keep `retry-after` and request IDs;
- map connection failures to the comparator's messages;
- do ADR 0039's follow-up.

Wave 9's lanes measured the retry gap: a 401 or a 500 ends after one request on the OpenAI path, where the comparator's path sends 11. `clearances/P09-terminal-errors.json` still says that P10's engine delivers these retries once it is on the base. It is on the base now, so that sentence overstates.

### 4. Catalogs, selection and access

- Read each Provider's model listing: a Default Model, bare IDs for OpenAI, the bare `/model` picker, and effort levels from the listing (ADR 0034, D46).
- Use `OPENAI_API_KEY` in an interactive launch. The approval dialog hard-codes an `sk-ant-` prefix (`src/adapters/input/tui/view.rs`).
- `/login <provider>` cannot replace a saved key.
- The saved key is decrypted on every redraw: `model_label` in `conversation.rs` calls `Chat::billing`, which calls `CredentialStore::load`.
- Decide whether print mode may use a saved key.
- Protected-store checks that M2's exit names and that are unverified: a real `CryptProtectData` failure and a null DPAPI buffer. The check under a separate Windows account belongs to P50.

### 5. P12: subscription sign-in

The ticket asks, per method, to complete or cancel a challenge, inspect status, expire or refresh, and disconnect, telling a local logout apart from a remote revocation. It needs one authorized test account per subscription method. The steps:

1. Widen the credential model. `Credential` holds an API key only, `Billing` has only `ApiUsage`, and `CredentialStore` (`load`, `save`, `remove`) takes no method parameter. The stored entry already names its method (`{"method":"api_key", ...}`).
2. Add `auth login`.
3. Build Claude subscription OAuth, with a warning that never blocks. ADR 0014 gives the warning's content: the terms risk, a possible account restriction, and per-token extra-usage billing. It is shown at login and once per Session, and it can be turned off. No wording exists yet.
4. Build the ChatGPT/Codex sign-in and its backend protocol as a separate adapter (ADR 0014), with no warning. The Codex CLI source is Apache-2.0; its `codex-rs/login`, `chatgpt`, `backend-client` and `core` crates show the protocol. Code adapted from it is listed in `THIRD_PARTY_NOTICES.md` with its license, under "Adapted code", which is empty today.

The live check stops at "login succeeds and one prompt gets a reply".

### 6. Print options that depend on a Provider

`--effort`, `--fallback-model`, `--max-budget-usd`, `--max-turns` and `--betas` all give `ryuzi: unsupported invocation` today. Their comparator contracts are measured in `fixtures/print/`: `effort-levels.json`, `fallback-model-after-529.json`, `max-budget-usd.json`, `max-turns.json`, `x-should-retry-true-529.json` and `retry-after-http-date-529-500.json`. No clearance cites them yet.

### Not deliverable

OpenCode Free refused a client that named itself honestly (measured 2026-12-06: `429 FreeUsageLimitError` on the first request); ADR 0017's amendment of 2026-12-13 directs the fingerprint the lane requires.

## What wave 9 left open in this area

**Observed on the merged code, and recorded only in ticket comments:**

- The OpenAI path has no retries (ticket 23, D49).
- With `SystemRoot` unset, the retry engine retries Winsock failure 10106 until the 120 s timeout, where the comparator exits in about 0.4 s. `clearances/P05-temporary-root-fallback.json` still describes one attempt (ticket 24, D49).
- Ctrl+C is sometimes lost during the Anthropic retry wait. It depends on timing (ticket 24).
- `reset-after-message-start-on-every-attempt-text` sent two requests once under load; 24 serial reruns sent one each (ticket 24).

**Unverified, by each ticket's own list:**

| Ticket | Unverified |
| --- | --- |
| P06 | Two-Provider paths through the live binary; JSON and stream-json output of a refused prompt with no key |
| P07 | A second Provider at binary level; `auth login`; a remote revocation; the effort and session-only entries; Ultracode |
| P08 | The live interactive request; 80x24 with several prompts, markdown, thinking or a server failure; usage rules known only from static reading |
| P09 | Bare `/logout` in the shell; `reasoning_effort` `none` for hosted models; print mode's error display |
| P10 | Stream interrupts after content; queued prompts; ADR 0034's options; the 4xx placeholder; account-limit 429s; `x-should-retry: true` on a persistent 400 (16 requests against the comparator's 11) |

## Code map

**The port and the service** (`src/application/chat.rs`)

- `trait Provider`: `id`, `name`, `connect` (log in and read the catalog), `unread` (the Model IDs listed before a login) and `stream` (send, report deltas and events, honor the interrupt).
- `Catalog`, `Request` (`model`, `messages`, `tools`, `context`), `Delta`, `Credential`, `Billing` and `trait CredentialStore`.
- `Chat`: `login`, `login_all`, `save_login`, `logout`, `logout_active` (ADR 0035), `offers`, `resolve`, `choose`, `choose_headless`, `submit`, `route` and `billing`.

**Model resolution**

- `src/domain/model.rs`: `SelectedModel::parse` splits at the first `::`. `resolve` returns the Provider, or `Empty`, `NoProvider`, `NotConnected`, `Ambiguous` or `Unknown`.
- `src/application/model.rs`: the source order is `--model`, then `ANTHROPIC_MODEL`, then the `model` setting of the local, project and user settings files. There is no built-in default (ADR 0020) and no `OPENAI_MODEL`.
- `src/adapters/input/selection.rs`: the refusal wording.

**Adapters** (`src/adapters/output/`)

- `anthropic.rs`: the request body, the event-stream reading, the retry engine's use, the non-streaming fallback, ADR 0039's follow-up, usage and the rate-limit headers. Environment: `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL` and `ANTHROPIC_CUSTOM_HEADERS`.
- `openai.rs`: the request body and the stream reading. Environment: `OPENAI_API_KEY` and `OPENAI_BASE_URL`.
- `http.rs` (the client), `sse.rs` (the event reader) and `credentials.rs` (`Protected<Dpapi>` and the in-memory store).

**Retries.** The rules are in `src/domain/retry.rs`; the loop and `Interrupt` are in `src/application/retry.rs`.

**Entry points**

- `src/main.rs` builds and registers the Providers: the interactive launch, print mode (`headless_chat` and the `unsupported` closure) and the `auth` commands (`access_chat`).
- `src/adapters/input/cli.rs`: `auth status`, `auth logout` and `--model`.
- `src/adapters/input/tui/conversation.rs`: `/login`, `/logout`, `/model`, the consent panel and the retry row.
- `src/adapters/input/tui.rs`: the launch's logins, the Model selection and the environment-key approval.
- `src/adapters/input/failure.rs`: the error displays.

## Contracts

**ADRs by subject**

| Subject | ADRs |
| --- | --- |
| Identity, and client identity rules | 0001, 0017, 0037 |
| Credentials | 0002, 0010 |
| Models and routing | 0018, 0020, 0034, 0036 |
| Login and logout | 0013, 0014, 0035, 0038 |
| When a request may be sent, and its shape | 0007, 0008, 0021, 0044 |
| Retries and Turns | 0009, 0039, 0040 |
| Settings and variables | 0004, 0006, 0016 |

**Fixtures and clearances**

- Every file under `fixtures/` is a measurement of the comparator (`"status": "characterized"` and an `evidenceId`). A `multiProvider` or `forRyuzi` note says where Ryuzi differs on purpose.
- A clearance under `clearances/` that cites only ADRs states Ryuzi's own extension behavior: `P06-consent-confirmation`, `P06-dispatch-restriction`, `P06-selection-states`, `P06-login-rule`, `P07-access-loss-keeps-history`, `P07-bare-logout-no-active-provider`, `P07-dpapi-failure` and `P09-openai-adapter`.
- Provider fixtures are in `fixtures/access/`, `fixtures/selection/`, `fixtures/settings/` and `fixtures/print/`.

## Running the tests

- The offline set: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`.
- Set `RYUZI_TEST_ROOT` to a folder outside your user profile that is not a drive root and is below no `AGENTS.md`, `.ryuzi`, `.ryuzi.json` or `.git` (`tests/common/mod.rs`).
- `tests/common/mock.rs` builds the mock provider (`tools/mock-provider`, see its README) once. It serves `/v1/messages` and `/v1/chat/completions` on loopback, and its `--respond` option scripts statuses, drops and resets.
- Pseudo-console tests are ignored by default: `terminal_access`, `terminal_model`, `terminal_openai` and `terminal_retry`. Run one file with `cargo test --test terminal_openai -- --ignored --test-threads=1`. They build `tools/conpty-capture`.
- Live tests are ignored by default and need the Ollama container: `terminal_live`, and the live tests in `print`, `stream_json` and `openai`. Start Docker Desktop after a reboot. Never stop, remove or reconfigure the container (ADR 0017).

## Rules that bind this work

- English for all repository content. No reference binaries, machine paths, raw captures or keys in version control (`CONTRIBUTING.md`).
- Provider I/O stays in adapters (`AGENTS.md`). No test-only flags (ADR 0008).
- Ryuzi's provider identity follows ADR 0017: its own identity by default, and the first-party subscription identity where the owner's amendment allows it (ADR 0037 covers the naming).
- Ryuzi never reads, copies or refreshes the credentials that Claude Code or Codex CLI store (ADR 0014).
- A ticket keeps `Clearance: pending` until the owner accepts each entry, and `Integrated: pending` until the checks pass and the owner integrates (`docs/agents/issue-tracker.md`). You are the owner, so you record both yourself.

## Working beside the waves

The waves keep changing code that provider work also touches. To keep merges small:

- **Yours:** `http.rs`, `sse.rs`, `openai.rs`, `credentials.rs`; the transport, retry, catalog and sign-in parts of `anthropic.rs`; `src/domain/model.rs`, `src/application/model.rs` and the retry modules; `selection.rs` and `failure.rs`; the `auth` commands; the `/login`, `/logout` and `/model` flows; `tools/mock-provider`; and the provider tests.
- **Shared:** the Anthropic request body. A wave that adds a message or tool shape extends `Request` and the Anthropic wire mapping. Mirroring it in the OpenAI adapter is yours.
- **Also shared:** `src/main.rs`, `src/adapters/input/print.rs` and `src/adapters/input/tui/conversation.rs`. Both sides change them, so keep changes there small.
- **The port:** tell the orchestrator before you change `trait Provider`, `Request` or `Delta`. Every wave ticket that sends a Turn depends on them.

Work in a worktree of your own, outside the main working folder. The waves' Decide and Integrate phases edit, test and commit in the main folder, and a branch switch or an edit there breaks them. Branch from `main`, and merge `main` into your branch after each wave. When a piece is ready, name the branch: the orchestrator merges it at the next wave boundary with the usual checks, so that the wave's regression lanes cover the combined code. Merge into local `main` yourself only when no wave is running.

## Decisions waiting for you

Wave 9 raised these (`plans/README.md`, "Open decisions"). Each has a recommendation.

- **D45, the bare-logout cases ADR 0035 leaves open.** The cases are implemented as proposed and pinned by tests. Recommended: accept them and say so in ADR 0035, then settle the glossary's 'Active provider' wording.
- **D46, effort and the session-only choice.** Every effort fixture depends on the comparator's built-in catalog, which ADR 0001 forbids Ryuzi to carry. Recommended: rule it together with the catalog work, with levels and defaults from each Provider's listing.
- **D49, the retry engine's scope.** Recommended: ADR 0009 applies to every Provider, and a Winsock failure without `SystemRoot` is not retried, as in the comparator.
- **D50, P10's own choices where nothing was measured.** Recommended: measure the comparator first wherever it has a counterpart (the json interrupt, `x-should-retry: true` on a 400, the repeated-529 limit's scope), and keep Ryuzi's choice only where it has none.
- **D51, P09's readings:** `reasoning_effort` `none`, bare IDs staying with Anthropic until the OpenAI catalog is read, finish reasons mapped to stop reasons, and `OPENAI_BASE_URL` including `/v1`. Recommended: accept the last three, and measure the first against a hosted model once TLS exists.
- **D52, P06's readings.** Six wording points in ADRs 0018, 0019, 0031 and 0036, check 5 and `P06-login-rule.json`. Recommended: settle them in one edit pass; no behavior changes.

Your own, from the work above:

- the TLS crate and the certificate roots;
- the wording of the Claude subscription warning;
- whether print mode may use a saved key;
- whether the Turn-control parts of P10 go back to the waves.
