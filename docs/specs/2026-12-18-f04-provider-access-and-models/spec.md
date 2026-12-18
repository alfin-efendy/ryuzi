---
title: "F04 Provider access and models: sign-in, credentials, Model selection, effort, usage and history consent"
spec_id: f04-provider-access-and-models
status: approved
size: standard
created: 2026-12-18
approved: "2026-12-18 by alfin-efendy (owner ruling 2026-12-18: live lane on OpenCode Free, ADR 0080)"
approved_digest: "sha256:98c4c834784cfc67e1bb4c41d03e759eaa2ce75647ee1979b7418a2f8ed7b1b3"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F04 Provider access and models: sign-in, credentials, Model selection, effort, usage and history consent

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F04: Providers and accounts, sign-in and sign-out, credentials, Model selection and the Model picker, effort, thinking and fast mode, usage, and the Provider-agnostic behaviour that exists only in Ryuzi (history-transfer consent, provider-qualified Models, Combos and subscription quota). Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a user with several Providers, I can authenticate, select a Model and decide who may receive prior turns." Its distinguishing observation: "The multi-provider scenario's three prompts go to Anthropic, Anthropic, then OpenAI. Login, cancelled selection and confirmation alone send no history. Test the protected credential store separately."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic". This family is where that one difference lives.

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in` or `own`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register parts.

## Goals, non-goals, anti-goals

- Goal: every F04 item the extraction method of the root spec returns is owned by one row here.
- Goal: the rows that exist only for Provider-agnostic access are marked `own` and cite the ADR that allows them, so that they are never counted as parity.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the stream-json records that a Model change or a sign-in writes. F01 owns their shapes (f01/R34, f01/R44).
- Anti-goal: a Model ID, an alias or a default that Ryuzi invents. Model IDs come from a Provider's catalog or the user's configuration (product-parity, "Routing, access and consent").

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | `auth status` (and `auth status --json`) prints two-space-indented JSON with `loggedIn`, `authMethod`, `apiProvider` and the key source, and never the key, as recorded; Ryuzi reports each Provider. | chunk-sk23fbq3.js: "lo.command("status").description("Show authentication status")"; research/register.md, the `auth status` rows | in; Deviates: ADR 0014 |
| **R2** | `auth status --text` prints one `Label: value` line per applicable property, each ending in LF. | chunk-sk23fbq3.js: ".option("--text","Output as plain text")"; research/register.md, the `auth status --text` row | in; Deviates: ADR 0014 |
| **R3** | `auth login` signs in from the command line, with `--email`, `--sso`, `--console` and `--claudeai` choosing how. | chunk-sk23fbq3.js: "lo.command("login").description("Sign in to your Anthropic account")" | in; Deviates: ADR 0014 |
| **R4** | `auth logout` (and `auth logout --json`) signs out and prints the recorded success line, also when no credential is stored. | chunk-7v9jayet.js: "var s="Successfully logged out from your Anthropic account.""; research/register.md, the `auth logout` row | in; Deviates: ADR 0035 |
| **R5** | `setup-token` sets up a long-lived authentication token for a subscription account. | chunk-sk23fbq3.js: "s.command("setup-token").description("Set up a long-lived authentication token" | in |
| **R6** | `/login` opens the Login panel ("Select login method:") in place of the composer; cancelling it before a choice sends nothing and saves no setting or credential; the `/login` records stay in the transcript, and no later Provider request carries them. | chunk-qs179zhm.js: "children:"Select login method:""; research/register.md, the `/login` cancelled row | in; Deviates: ADR 0061, ADR 0013 |
| **R7** | `/logout` signs out of the Provider in use and keeps the open Session. | chunk-apeq4vjx.js: "type:"local-jsx",name:"logout",description:"Sign out from your Anthropic account"" | in; Deviates: ADR 0035 |
| **R8** | `/status` opens the Settings panel on its Status tab: version, Session, folder, account, Model and effort, servers and setup warnings, without a request. | chunk-apeq4vjx.js: "type:"local-jsx",name:"status",description:"Show version, account, model, MCP servers" | in; Deviates: ADR 0061 |
| **R9** | An API key in the environment is asked about once at the first launch ("Do you want to use this API key?"), is never saved, and once approved comes before a saved credential. | chunk-nc8spxrb.js: "children:"Do you want to use this API key?""; research/register.md, the approving an environment key row | in |
| **R10** | A bearer token from the environment and a key from an `apiKeyHelper` script authenticate requests, and `auth status` names their source. | chunk-w5hzhzjk.js: "apiKeyHelper:()=>n().optional().describe("Path to a script that outputs authentication values""; research/register.md, the `auth` with a token or an `apiKeyHelper` row | in |
| **R11** | A subscription OAuth token, refresh token and scopes given in the environment or by a file descriptor sign the run in, with the recorded wait after a 401 and the refresh lock. | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_TOKEN:()=>so" | in |
| **R12** | Workload identity federation (a federation rule, an organization, a workspace and an identity token file) and named configuration profiles authenticate requests. | chunk-gw03y702.js: "ANTHROPIC_FEDERATION_RULE_ID:()=>A_" | in |
| **R13** | The Provider's endpoint follows the base URL variable or a Unix socket, and the account commands connect to it only for the recorded purposes. | chunk-gw03y702.js: "ANTHROPIC_BASE_URL:()=>pa"; research/register.md, the purpose of the `CONNECT` attempts row | in |
| **R14** | Without a credential the shell opens, keeps a configured Model, and refuses a submitted prompt at once with "Not logged in · Please run /login", sending nothing. | chunk-apeq4vjx.js: "GXs="Not logged in \xB7 Please run /login""; research/register.md, the no-key rows | in |
| **R15** | A credential saved at sign-in is reloaded after a restart; a save that fails is an error and nothing is saved; removing one Provider's credential keeps the others. | chunk-sk23fbq3.js: "lo.command("logout").description("Log out from your Anthropic account")"; research/register.md, the relaunch after a save row | in; Deviates: ADR 0002 |
| **R16** | Managed settings and variables restrict sign-in: a forced login method, required organizations, the allowed API Providers, and the disabled `/login` and `/logout`. | chunk-w5hzhzjk.js: "forceLoginOrgUUID:()=>ct([Oi(),P(Oi())]).optional().describe("Organization UUID to require for OAuth login." | in |
| **R17** | The cloud platforms Amazon Bedrock, Bedrock Mantle, Anthropic on AWS, Google Vertex AI, Anthropic on Google Cloud and Microsoft Foundry are selected by their variables and authenticate with each platform's credentials, region, endpoint and refresh scripts. | chunk-gw03y702.js: "CLAUDE_CODE_USE_BEDROCK:()=>Aa"; chunk-w5hzhzjk.js: "awsAuthRefresh:()=>n().optional().describe("Path to a script that refreshes AWS authentication"" | in |
| **R18** | `/setup-bedrock` and `/setup-vertex` change the platform's authentication, region and pinned Models, and are shown only when that platform is selected. | chunk-apeq4vjx.js: "type:"local-jsx",name:"setup-bedrock",description:"Change Amazon Bedrock authentication" | in |
| **R19** | A desktop or programmatic host supplies and refreshes the credential and the account's identity, plan and rate-limit tier for the run (ADR 0076). | chunk-gw03y702.js: "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST:()=>Qa"; chunk-ht86dyvc.js: "new wi("--host-auth-is-org-sign-in","The ANTHROPIC_AUTH_TOKEN this host manages" | deferred: server and web-app phase |
| **R20** | `--enable-auth-status` makes a programmatic run report its sign-in progress. | chunk-ht86dyvc.js: "new wi("--enable-auth-status","Enable auth status messages in SDK mode"" | in |
| **R21** | Sign-in through an organization's cloud gateway (`auth login --organization-gateway`, `--gateway-json`, the forced gateway URL and the gateway's Model discovery) (ADR 0076). | chunk-sk23fbq3.js: "new wi("--organization-gateway","Sign in to your organization's gateway" | deferred: server and web-app phase |
| **R22** | `--model` selects the Model of the Session by alias or full ID; in print mode one request carries the resolved ID unchanged, and an unknown ID is handled as recorded. | chunk-ht86dyvc.js: ".option("--model <model>","Model for the current session"; research/register.md, the `--model` rows | in; Deviates: ADR 0036 |
| **R23** | `ANTHROPIC_MODEL` and the `model` setting choose the Model in the recorded order of precedence, and the header names the Model. | chunk-w5hzhzjk.js: "model:()=>n().optional().describe("Override the default model used by Claude Code""; research/register.md, the `ANTHROPIC_MODEL` row | in |
| **R24** | `/model` opens the Select model picker: numbered entries, the checked Model, digits, Enter saves a default, `s` applies to this Session only, and a warm switch with history asks "Switch model?"; the picker's records stay in the transcript, and no later Provider request carries them. | chunk-7efwbsvy.js: "Et=At?"Switch model?":"Change effort level?""; research/register.md, the `/model` rows | in; Deviates: ADR 0061, ADR 0013 |
| **R25** | `/model <id>` checks the ID with a one-token request and writes the recorded "Set model to" result row; the command's records stay in the transcript, and no later Provider request carries them. | chunk-apeq4vjx.js: "i6e="Set model to ",a6e=" and saved as your default for new sessions""; research/register.md, the `/model`'s result rows row | in; Deviates: ADR 0013 |
| **R26** | The default-Model variables remap the aliases and the picker's rows, with their names and descriptions, and add one custom Model option. | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_OPUS_MODEL:()=>sP" | in |
| **R27** | A helper Model, chosen by the key form and the helper variable, names the Session; it is not the Model of the conversation. | chunk-gw03y702.js: "ANTHROPIC_SMALL_FAST_MODEL:()=>tP"; research/register.md, the session-naming rows | in |
| **R28** | Settings restrict and reorder the Models a user can select: an allowlist and its match rule, a denylist, the enforced default, the picker's rows and per-platform Model ID overrides. | chunk-w5hzhzjk.js: "availableModels:()=>P(n()).optional().describe('Allowlist of models that users can select." | in |
| **R29** | When the account cannot use the selected Model, the run falls back along the recorded ladder unless the fallback variables of f05/R36 turn the fallback off or `CLAUDE_CODE_SKIP_MODEL_ACCESS_MEMORY` its memory. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK:()=>FP" | in |
| **R30** | A Model the build does not know is given an assumed context window with the recorded warning, and the 1M context window can be turned off. | chunk-dwrsmw7f.js: "so it assumes a context window of ${ir(d)} tokens" | in |
| **R31** | A signed Model catalog or client data document from a URL decides the offered Models and their per-Model data (ADR 0076). | chunk-ht86dyvc.js: "new wi("--client-data-url <url>","URL for a signed configuration document" | deferred: server and web-app phase |
| **R32** | Print mode with no configured Model reports how to configure one before any request. | chunk-ht86dyvc.js: ".option("--model <model>","Model for the current session"; research/register.md, the multi-provider rows | in; Deviates: ADR 0020 |
| **R33** | The picker's effort row: Left and Right step the level and clamp at both ends, and `s` keeps the changed effort for this Session. | chunk-7efwbsvy.js: "Et=At?"Switch model?":"Change effort level?""; research/register.md, the effort keys in the picker rows | in |
| **R34** | `/effort` opens the Effort panel without an argument and sets a level with one; Ultracode is offered as the build allows. | chunk-apeq4vjx.js: "type:"local-jsx",name:"effort",description:"Set the model's effort level"" | in; Deviates: ADR 0061 |
| **R35** | `--effort` and the effort variable set the level of the Session, warn about an unknown level, and leave effort out for a Model without it. | chunk-ht86dyvc.js: "new wi("--effort <level>"" | in |
| **R36** | A saved effort is kept per Model in the settings and comes back at the next launch. | chunk-w5hzhzjk.js: "effortLevel:()=>B(["low"" | in |
| **R37** | `maxEffortLevel` clamps every effort above it, from any source, without a notice. | chunk-w5hzhzjk.js: "maxEffortLevel:()=>B(tl).optional().catch(void 0).describe("Maximum effort level." | in |
| **R38** | Thinking is turned on, off or adaptive, and its token budget set, by `--thinking`, `--max-thinking-tokens`, the `alwaysThinkingEnabled` setting and the thinking variables, which also choose whether interleaved thinking and `ultrathink` apply. | chunk-ht86dyvc.js: "new wi("--thinking <mode>","Thinking mode: enabled (equivalent to adaptive)" | in |
| **R39** | `/fast`, `--fast-mode` and the fast-mode settings turn fast mode on or off, per Session or saved. | chunk-apeq4vjx.js: "type:"local-jsx",name:"fast",get description(){return" | in |
| **R40** | `--betas`, the beta variables and the custom header variable add headers to the Provider's requests. | chunk-ht86dyvc.js: ".option("--betas <betas...>","Beta headers to include in API requests" | in |
| **R41** | `/usage` (aliases `/cost` and `/stats`) shows the Session's cost, plan usage and activity on the Usage tab of the Settings panel. | chunk-apeq4vjx.js: "type:"local-jsx",name:"usage",aliases:["cost","stats"]" | in; Deviates: ADR 0060 |
| **R42** | `modelPricing` prices the reported spend at contracted rates. | chunk-w5hzhzjk.js: "modelPricing:()=>u({multiplier:Tyl(),overrides:Te(n(),Eyl()).optional()}).optional().describe("Price usage at your organization's contracted" | in |
| **R43** | The vendor's plan and limit commands: `/upgrade`, `/usage-credits`, `/extra-usage`, `/rate-limit-options`, `/pro-trial-expired`, `/low-priority` and `/limit-reset`, and the variable that turns `/extra-usage` off. | chunk-apeq4vjx.js: "type:"local-jsx",name:"upgrade",description:"Upgrade your plan for higher rate limits" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R44** | The server-side advisor tool: `/advisor`, `--advisor`, `advisorModel` and its variables. | chunk-apeq4vjx.js: "type:"local-jsx",name:"advisor",description:"Let Claude consult a stronger model at key moments"" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R45** | The vendor's own sign-in endpoints and client registrations (custom, local and staging OAuth). | chunk-gw03y702.js: "CLAUDE_CODE_CUSTOM_OAUTH_URL:()=>Go" | Withdrawn (2026-12-18: not-copied: identity, ADR 0014) |
| **R46** | `/connect` (with `/login` as its alias, and `/login PROVIDER`) lists the Providers with their state and opens each Provider's accounts and sign-in methods, subscription first and API key last, without showing a credential. | none in the reference: Ryuzi's own (ADR 0061) | own: ADR 0061 |
| **R47** | Ryuzi signs in to Claude and ChatGPT subscriptions and Antigravity with its own sign-in, shows the Claude subscription warning, and offers OpenCode Free without sign-in. | none in the reference: Ryuzi's own (ADR 0014, ADR 0017) | own: ADR 0014 |
| **R48** | A ChatGPT subscription's usage and entitlement refusals are final for the account, and logout revokes the sign-in and always deletes it locally. | none in the reference: Ryuzi's own; research/interaction-contract.md, "2026-12-17 — ChatGPT subscription refusals and revoking a sign-in at logout" | own: ADR 0069 |
| **R49** | One resolver serves print, interactive and protocol callers: `--model <provider-id>::<model-id>` names a Provider, a bare ID resolves to the active Provider or one connected Provider, and an ambiguous or unconnected ID sends nothing. | none in the reference: Ryuzi's own (ADR 0036) | own: ADR 0036 |
| **R50** | Prior turns reach a different Provider only after explicit consent bound to the Session, checked before every dispatch; only a new submitted prompt releases the first transfer, and a headless run that needs consent fails before dispatch. | none in the reference: Ryuzi's own (product-parity, "Routing, access and consent") | own: ADR 0010, ADR 0075 |
| **R51** | Combos route a Turn over ordered Provider accounts and Models by a strategy, pass over a refused account, remember a confirmed limit, and are managed in the Model picker and with `ryuzi combo`. | none in the reference: Ryuzi's own (ADR 0061, ADR 0062) | own: ADR 0062 |
| **R52** | The quota and reset credits of each signed-in subscription account are shown on the Usage tab and by `ryuzi usage`, and a reset credit is redeemed only after confirmation. | none in the reference: Ryuzi's own (ADR 0060) | own: ADR 0060 |
| **R53** | `ryuzi auth` manages accounts from scripts (setup, login, accounts, use, rename, move, status, logout, models, test), and print mode takes `--account`. | none in the reference: Ryuzi's own (ADR 0061) | own: ADR 0061 |
| **R54** | `autoContinueAtUsageLimit` waits for a subscription usage limit to reset and continues the task, and without it the limit dialog offers the wait as a choice. | chunk-w5hzhzjk.js: "autoContinueAtUsageLimit:()=>M().optional().describe("When a claude.ai usage limit stops your session" | in |
| **R55** | `switchModelsOnFlag` switches to a different Model when safeguards flag a message, and without it the Session pauses. | chunk-w5hzhzjk.js: "switchModelsOnFlag:()=>M().optional().describe("When safeguards flag a message, automatically switch to a different model" | in |
| **R56** | Internal switches of the Provider connection and sign-in that change no behaviour a user or a script can observe: the third-party default probes, request compression and incremental bodies, connection pooling and certificate repairs, the identity and email a host hands down, and the credential store's folder. | chunk-gw03y702.js: "CLAUDE_CODE_3P_PROBE_WROTE_HAIKU_DEFAULT:()=>pP" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R57** | Requests to the Provider follow the proxy variables (`HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY` and their `CLAUDE_CODE_` forms), the extra CA certificates (`NODE_EXTRA_CA_CERTS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`, `CLAUDE_CODE_CERT_STORE`), the client certificate for mTLS and the proxy authentication helper (`proxyAuthHelper`). | chunk-w5hzhzjk.js: ",proxyAuthHelper:()=>n().optional().describe("Shell command that outputs a Proxy-Authorization header value (E" | in |

Acceptance examples:

- R1: Given a fresh profile and no credential, when `ryuzi auth status` runs, then stdout is two-space-indented JSON with `loggedIn: false` for each Provider, as `tests/fixtures/access/auth-status-no-key.json` records for the reference, and the exit status is the recorded one.
- R6: Given the shell, when `/login` is entered and Esc pressed before a choice, then the panel closes with "Login interrupted", nothing is saved and no request is sent (`tests/fixtures/access/login-menu-cancel-120x40.json`).
- R9: Given `ANTHROPIC_API_KEY` set at the first launch, when the user approves it, then the key is used and never written to the profile, and the next launch does not ask again.
- R14: Given no credential and a configured Model, when a prompt is submitted, then it is echoed and refused with the recorded line and no Provider request is sent.
- R24: Given a populated Session, when the user picks a Model of the same Provider in `/model` and confirms "Switch model?", then the next prompt goes to that Model and no history is sent before it.
- R50: Given a Session whose history went to Anthropic, when the user selects an OpenAI Model and declines the transfer, then the Active Model is unchanged and nothing is sent; when the user accepts, then nothing is sent until the next submitted prompt, which goes to OpenAI with the history.
- R49: Given two connected Providers that both list `m1` and neither active, when `ryuzi -p --model m1` runs, then the candidates are listed, the exit status is 1 and no inference request is sent.

Notes on the rows:

- R1 to R8 and R22 to R25 carry `Deviates:` because Ryuzi serves several Providers where the reference serves one; the reference's own lines and frames stay wherever a single Provider is in use (ADR 0014, ADR 0035, ADR 0036, ADR 0061).
- R6, R24 and R25 also carry `Deviates: ADR 0013`, and each states the difference: the `/login` and `/model` records appear in the transcript as the reference shows them, but they are stored as non-turn events and never sent to a Provider, so a request after them differs from the reference's by their absence (D14).
- R43 withdraws commands only: ADR 0038 reports a hidden built-in that serves the vendor's hosted service, and names `/upgrade`, `/usage-credits` and `/rate-limit-options`; `/extra-usage`, `/pro-trial-expired`, `/low-priority` and `/limit-reset` are hidden built-ins of the same kind. The two settings R54 and R55 are behaviour of the client that a user signed in to a Claude subscription can reach, and no ADR withdraws them (D13).
- The stream-json records that these rows cause (`auth_status`, `system/model_fallback`, `system/per_turn_effort_changed` and the others) are F01's shapes (f01/R34, f01/R44). The control subtypes that set a Model, a thinking budget or a sign-in over the control protocol (`set_model`, `set_max_thinking_tokens`, `claude_authenticate` and the others) are F11's.
- The keybinding actions of the picker and the Effort panel (`modelPicker:*`, `effortSlider:*`, `chat:modelPicker`, `chat:fastMode`, `chat:thinkingToggle`) are F02's; R24, R33 and R34 own what they do.
- `--fallback-model`, `fallbackModel` and `FALLBACK_FOR_ALL_PRIMARY_MODELS` (an overloaded Model) are F05's; R29 owns only the fallback when the account cannot use a Model.
- The product variables `CLAUDE_CODE_<X>` and `CLAUDE_<X>` of these rows are read as `RYUZI_<X>`; Provider-owned variables keep their names (ADR 0004).

## Current state

The survey of 2026-12-17 traced 57 capabilities over F04, F05 and F06 (notes in the run's research folder of the main checkout, `ref-f04-f05-f06.md` and its detail file). For F04:

- `auth status`, `auth status --text` and `auth logout` are compared with their fixtures in `apps/cli/tests/cli_auth.rs`. Ryuzi reports each Provider and logs out the Provider in use (ADR 0035).
- The Login panel, the environment-key question, `/logout` and `/status` are compared at AS2 in `apps/cli/tests/terminal_access.rs` and the panel tests under `apps/cli/src/adapters/input/tui/tests/`.
- The `/model` picker and the Effort panel replay their recordings in `apps/cli/src/adapters/input/tui/tests/model_picker.rs` and `effort_panel.rs`. Print mode's `--model` and `--effort` are compared in `apps/cli/tests/print.rs`.
- Saved credentials use DPAPI (`crates/ryuzi-engine/src/adapters/output/credentials.rs`). The history-transfer consent, the one resolver, Combos and the subscription quota are built and tested offline (`crates/ryuzi-engine/src/application/chat/tests.rs`, `crates/ryuzi-engine/src/domain/model.rs`, `apps/cli/tests/provider_accounts.rs`). The live three-prompt route switches between two OpenCode Free Models in one Session (`apps/cli/tests/terminal_live.rs`).
- Ryuzi accepts `availableModels`, `maxEffortLevel`, `alwaysThinkingEnabled`, `forceLoginMethod` and the other F04 settings as known keys only, knows `--thinking`, `--max-thinking-tokens`, `--fast-mode` and `--enable-auth-status` only to refuse an invocation that uses them (`ryuzi: unsupported invocation`), and reads none of the cloud-platform variables.
- The verbatim register part of this family is [research/register.md](research/register.md), and the interaction contract part is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The routing, access and consent rules of the root spec (product-parity, "Routing, access and consent") bind R46 to R53.
- Live Provider proof uses OpenCode Free with a Model chosen from the free catalog at run time (ADR 0080). A subscription Provider is checked only until login succeeds and one prompt gets a reply (ADR 0014, ADR 0017).

## Approaches considered

1. **One row per observable capability, with groups of variables and keys that share one behaviour in one row (chosen).** The surface list still names every item. The cloud-platform variables, for example, share R17.
2. One row per variable or key. Rejected: some 170 variables, most of them the credential chains of three cloud SDKs, would become rows that differ only in a name.
3. Leaving the Ryuzi-only behaviour out of the family spec, in ADRs only. Rejected: the index would then not count the work of the one intended difference, and a ledger could not show its state.

## Design

### Ownership in this family

- F04's root options are the ones whose effect is the Model, its effort, thinking or speed, the Provider's request headers, or sign-in: `--model`, `--effort`, `--thinking`, `--max-thinking-tokens`, `--fast-mode`, `--betas`, `--include-unsupported-models`, `--launch-model-request`, `--client-data-url`, `--allow-other-models`, `--advisor`, `--enable-auth-status` and `--host-auth-is-org-sign-in`. `--fallback-model`, `--max-budget-usd` and `--task-budget` are F05's.
- The `auth` subcommand, its subcommands and their options, and `setup-token`, are F04's. The `gateway` subcommand (running the enterprise gateway) and the `xaa` subcommand (an MCP identity provider) are not: they belong to F14 and F11.
- Thinking mode and its budget belong to F04, beside effort, because they are request parameters of the Model; how thinking is shown (`--thinking-display`, `showThinkingSummaries`) is F05's thinking display.
- `/status` belongs to F04, because it reports the account and the Model; the other tabs of the Settings panel (`/config`) belong to F09.
- The vendor's plan, limit and credit commands belong to F04 (quota and usage), and are withdrawn (R43). `/privacy-settings`, `/passes` and `/access` (the verification programs of the account) are account services of the vendor that are not access, and belong to F14.
- Sign-in through an organization's cloud gateway belongs to F04 (R21); the gateway itself, its subcommand and its own variables (`CLAUDE_GATEWAY_*`) belong to F14.
- Model variables of sub-agents, background classifiers, workflows and auto mode (`CLAUDE_CODE_SUBAGENT_MODEL`, `CLAUDE_CODE_BG_CLASSIFIER_MODEL`, `CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL`, `CLAUDE_CODE_AUTO_MODE_MODEL` and the like) belong to the families of those features (F12, F08).

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` or `own` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F04 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A setting key that Ryuzi accepts as known but does not apply leaves its row `unmeasured` or `measured`; accepting the key is not the capability.
- An option Ryuzi parses without an effect is refused with `ryuzi: unsupported invocation` and exit 1 until its row is delivered (f01/R9 owns the parse).
- A credential, a key fragment or an account's internal ID never appears on a screen, in a log, in a Session record or in an export (product-parity, "Data, recovery and trust").
- Login and catalog discovery send no Session content; a cancelled selection and a confirmation alone send no history (R46, R50).
- A Provider that is not one of Ryuzi's own Providers but that the reference supports (the cloud platforms of R17 and R18) stays `in` until a decision withdraws it (D3); the ledger records it as `unmeasured`.

## Testing decisions

- The seams are those of the root spec. AS1 for `auth`, `setup-token` and print mode's `--model` and `--effort`. AS2 on conhost for the Login panel, the picker, the Effort panel, `/status` and `/usage` (ADR 0001). AS3 with recording Provider endpoints for the destination, the exact Model ID, consent and non-dispatch (R22, R49, R50). AS6 for the protected store under DPAPI (R15) and for the live Model switch on OpenCode Free (R47, ADR 0080).
- A subscription sign-in is proven live only until login succeeds and one prompt gets a reply (ADR 0014).
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 28 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 28.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The rows that exist only for Provider-agnostic access (R46 to R53) are `own` rows of this family, each citing the ADR that allows it | `own` rows here; ADRs only | `own` rows here | agent's call |
| D2 | The `auth` rows, the Login panel, `/logout`, `/status`, `--model`, `ANTHROPIC_MODEL` and `/model` carry `Deviates:`, because Ryuzi serves several Providers there (ADR 0014, ADR 0018, ADR 0035, ADR 0036, ADR 0061) | mark them; leave `in` | mark them | agent's call |
| D3 | The cloud platforms (R17, R18: Bedrock, Bedrock Mantle, Anthropic on AWS, Vertex AI, Anthropic on Google Cloud and Foundry) are `in`. Under product-parity/D1, D3 and D4 they are capabilities of the reference that a user can reach, and no ADR or owner ruling withdraws or defers them: a search of `docs/adr` and the old plans folder under `docs/` on 2026-12-18 found only ADR 0003, which quotes the reference's `--bare` help, and the compatibility register, which lists `/setup-bedrock` and `/setup-vertex` as hidden. A later ruling that withdraws them amends this row | `in` until withdrawn; withdrawn as `not-copied` without a source | `in` until withdrawn | orchestrator, under the owner's delegation (2026-12-18) |
| D4 | Host-supplied credentials (R19), gateway sign-in (R21) and the signed Model catalog document (R31) are `deferred: server and web-app phase` under product-parity/D5 and product-parity/D19 | deferred; in; not-copied | deferred | agent's call |
| D5 | The vendor's plan and limit commands (R43) and the advisor tool (R44) are `not-copied: vendor-hosted` under ADR 0038, which reports hidden built-ins that serve the vendor's hosted service unavailable | not-copied; deferred | not-copied | agent's call |
| D6 | The vendor's own sign-in endpoints (R45) are `not-copied: identity` under ADR 0014, because Ryuzi's sign-in flows are its own | not-copied; in | not-copied | agent's call |
| D7 | Thinking mode and its budget (R38) and fast mode (R39) belong to F04 beside effort; the thinking display stays with F05 | F04; F05 | F04 | agent's call |
| D8 | `/status` belongs to F04 because it reports the account and the Model; `/config` stays with F09 | F04; F09 | F04 | agent's call |
| D9 | `/privacy-settings`, `/passes` and `/access` belong to F14 (account services of the vendor that are not access); the plan, limit and credit commands belong to F04 (quota and usage) | split; all to F04; all to F14 | split | agent's call |
| D10 | Gateway sign-in (R21) belongs to F04; the gateway, its subcommand and `CLAUDE_GATEWAY_*` belong to F14 | split; all to F14 | split | agent's call |
| D11 | The env-var items of F04 are the names of the two env-var searches that name a credential, sign-in, a cloud platform's credential chain, a Model, effort, thinking, fast mode, betas or headers, read one by one; names of other features that merely contain such a word are left to their families (research/surface.md, Completeness) | this reading; every name of the searches | this reading | agent's call |
| D12 | The Model-access fallback (R29) belongs to F04 (Model selection); the overload fallback (`--fallback-model`) stays with F05 | split; all to F05 | split | agent's call |
| D13 | `autoContinueAtUsageLimit` (R54) and `switchModelsOnFlag` (R55) are `in`, apart from R43: ADR 0038 covers commands, not these settings, and both act in the client of a user signed in to a Claude subscription (R47), by the reasoning of D3 | `in`; withdrawn with R43 | `in` | agent's call (R10 verification, 2026-12-18) |
| D14 | The `/login` row (R6) and the two `/model` rows (R24, R25) cite the deviation of ADR 0013 and state it in their capability, because the records of those commands never reach a Provider request; F06 has no row on what a request carries after a command | state and mark them; leave them at ADR 0061 and `in` | state and mark them | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 28).

## Out of scope

- The stream-json record shapes (F01) and the control protocol subtypes (F11).
- Retries, rate limits, the overload fallback and budgets (F05).
- The keybinding actions of the picker and the panels (F02).
- The vendor's hosted gateway, privacy settings and referral passes (F14).

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0010](../../adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md), [0013](../../adr/0013-command-records-are-not-turns.md), [0014](../../adr/0014-providers-and-subscription-login.md), [0017](../../adr/0017-live-proof-against-a-local-ollama-server.md), [0018](../../adr/0018-show-the-model-origin-with-the-active-model.md), [0020](../../adr/0020-require-a-configured-model-in-print-mode.md), [0035](../../adr/0035-log-out-of-the-active-provider-only.md), [0036](../../adr/0036-one-model-resolver-for-print-and-interactive-modes.md), [0038](../../adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), [0060](../../adr/0060-show-subscription-quota-and-reset-credits-in-usage.md), [0061](../../adr/0061-open-provider-access-and-model-selection-from-two-commands.md), [0062](../../adr/0062-pass-over-a-refused-account-and-remember-a-confirmed-limit-in-a-combo.md), [0069](../../adr/0069-revoke-a-chatgpt-subscription-sign-in-at-logout-and-always-delete-locally.md), [0080](../../adr/0080-run-live-proof-on-opencode-free.md)
