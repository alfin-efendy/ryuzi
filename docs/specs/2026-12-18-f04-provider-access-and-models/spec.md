---
title: "F04 Provider access and models: sign-in, credentials, Model selection, effort, usage and history consent"
spec_id: f04-provider-access-and-models
status: approved
size: standard
created: 2026-12-18
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:217556f5d16362149737f19310765cd049c544c058970e4fa66927f3ae1eadbd"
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
| **R3** | `auth login` signs in from the command line, with `--email`, `--sso`, `--console` and `--claudeai` choosing how, and `login` and `logout` typed as a command name the `auth` command and start no Session. | chunk-sk23fbq3.js: "lo.command("login").description("Sign in to your Anthropic account")"; changelog 2.1.345: "`claude login` and `claude logout` to point you to `claude auth login`" | in; Deviates: ADR 0014 |
| **R4** | `auth logout` (and `auth logout --json`) signs out and prints the recorded success line, also when no credential is stored. | chunk-7v9jayet.js: "var s="Successfully logged out from your Anthropic account.""; research/register.md, the `auth logout` row | in; Deviates: ADR 0035 |
| **R5** | `setup-token` sets up a long-lived authentication token for a subscription account. | chunk-sk23fbq3.js: "s.command("setup-token").description("Set up a long-lived authentication token" | in |
| **R6** | `/login` opens the Login panel ("Select login method:") in place of the composer; cancelling it before a choice sends nothing and saves no setting or credential; the `/login` records stay in the transcript, and no later Provider request carries them. | chunk-qs179zhm.js: "children:"Select login method:""; research/register.md, the `/login` cancelled row | in; Deviates: ADR 0061, ADR 0013 |
| **R7** | `/logout` signs out of the Provider in use and keeps the open Session. | chunk-apeq4vjx.js: "type:"local-jsx",name:"logout",description:"Sign out from your Anthropic account"" | in; Deviates: ADR 0035 |
| **R8** | `/status` opens the Settings panel on its Status tab: version, Session, folder, account, Model and effort, servers and setup warnings, without a request. | chunk-apeq4vjx.js: "type:"local-jsx",name:"status",description:"Show version, account, model, MCP servers" | in; Deviates: ADR 0061 |
| **R9** | An API key in the environment is asked about once at the first launch ("Do you want to use this API key?"), is never saved, and once approved comes before a saved credential. | chunk-nc8spxrb.js: "children:"Do you want to use this API key?""; research/register.md, the approving an environment key row | in |
| **R10** | A bearer token from the environment and a key from an `apiKeyHelper` script authenticate requests, and `auth status` names their source. | chunk-w5hzhzjk.js: "apiKeyHelper:()=>n().optional().describe("Path to a script that outputs authentication values""; research/register.md, the `auth` with a token or an `apiKeyHelper` row | in |
| **R11** | A subscription OAuth token, refresh token and scopes given in the environment or by a file descriptor sign the run in, with the recorded wait after a 401 and the refresh lock. | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_TOKEN:()=>so" | in |
| **R12** | Workload identity federation (a federation rule, an organization, a workspace and an identity token file) and named configuration profiles authenticate requests. | chunk-gw03y702.js: "ANTHROPIC_FEDERATION_RULE_ID:()=>A_" | in; Deviates: ADR 0014 |
| **R13** | The Provider's endpoint follows the base URL variable or a Unix socket, and the account commands connect to it only for the recorded purposes. | chunk-gw03y702.js: "ANTHROPIC_BASE_URL:()=>pa"; research/register.md, the purpose of the `CONNECT` attempts row | in |
| **R14** | Without a credential the shell opens, keeps a configured Model, and refuses a submitted prompt at once with "Not logged in · Please run /login", sending nothing. | chunk-apeq4vjx.js: "GXs="Not logged in \xB7 Please run /login""; research/register.md, the no-key rows | in |
| **R15** | A credential saved at sign-in is reloaded after a restart; a save that fails is an error and nothing is saved; removing one Provider's credential keeps the others. | chunk-sk23fbq3.js: "lo.command("logout").description("Log out from your Anthropic account")"; research/register.md, the relaunch after a save row | in; Deviates: ADR 0002 |
| **R16** | Managed settings and variables restrict sign-in: a forced login method, required organizations, the allowed API Providers, and the disabled `/login` and `/logout`. | chunk-w5hzhzjk.js: "forceLoginOrgUUID:()=>ct([Oi(),P(Oi())]).optional().describe("Organization UUID to require for OAuth login." | in |
| **R17** | The cloud platforms Amazon Bedrock, Bedrock Mantle, Anthropic on AWS, Google Vertex AI, Anthropic on Google Cloud and Microsoft Foundry are selected by their variables and authenticate with each platform's credentials, region, endpoint and refresh scripts. | chunk-gw03y702.js: "CLAUDE_CODE_USE_BEDROCK:()=>Aa"; chunk-w5hzhzjk.js: "awsAuthRefresh:()=>n().optional().describe("Path to a script that refreshes AWS authentication"" | in |
| **R18** | `/setup-bedrock` and `/setup-vertex` change the platform's authentication, region and pinned Models, and are shown only when that platform is selected. | chunk-apeq4vjx.js: "type:"local-jsx",name:"setup-bedrock",description:"Change Amazon Bedrock authentication" | in |
| **R19** | A desktop or programmatic host supplies and refreshes the credential and the account's identity, plan and rate-limit tier for the run (ADR 0076). | chunk-gw03y702.js: "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST:()=>Qa"; chunk-ht86dyvc.js: "new wi("--host-auth-is-org-sign-in","The ANTHROPIC_AUTH_TOKEN this host manages" | deferred: server and web-app phase |
| **R20** | `--enable-auth-status` makes a programmatic run report its sign-in progress. | chunk-ht86dyvc.js: "new wi("--enable-auth-status","Enable auth status messages in SDK mode"" | in |
| **R21** | Sign-in through an organization's cloud gateway (`auth login --organization-gateway`, `--gateway-json`, the forced gateway URL and the gateway's Model discovery), and company sign-in through the identity provider that managed settings name (ADR 0076). | chunk-sk23fbq3.js: "new wi("--organization-gateway","Sign in to your organization's gateway"; changelog 2.1.347: "Added company sign-in through device management: set `inferenceIdpOidc` and `ANTHROPIC_BASE_URL` in managed settings" | deferred: server and web-app phase |
| **R22** | `--model` selects the Model of the Session by alias or full ID; in print mode one request carries the resolved ID unchanged, and an unknown ID is handled as recorded. | chunk-ht86dyvc.js: ".option("--model <model>","Model for the current session"; research/register.md, the `--model` rows | in; Deviates: ADR 0036 |
| **R23** | `ANTHROPIC_MODEL` and the `model` setting choose the Model in the recorded order of precedence, and the header names the Model. | chunk-w5hzhzjk.js: "model:()=>n().optional().describe("Override the default model used by Claude Code""; research/register.md, the `ANTHROPIC_MODEL` row | in |
| **R24** | `/model` opens the Select model picker: numbered entries, the checked Model, digits, Enter saves a default, `s` applies to this Session only, and a warm switch with history asks "Switch model?"; the picker's records stay in the transcript, and no later Provider request carries them. | chunk-7efwbsvy.js: "Et=At?"Switch model?":"Change effort level?""; research/register.md, the `/model` rows | in; Deviates: ADR 0061, ADR 0013 |
| **R25** | `/model <id>` checks the ID with a one-token request and writes the recorded "Set model to" result row; the command's records stay in the transcript, and no later Provider request carries them. | chunk-apeq4vjx.js: "i6e="Set model to ",a6e=" and saved as your default for new sessions""; research/register.md, the `/model`'s result rows row | in; Deviates: ADR 0013 |
| **R26** | The default-Model variables remap the aliases and the picker's rows, with their names, descriptions and supported capabilities, set what `default` means, and add one custom Model option. | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_OPUS_MODEL:()=>sP" | in |
| **R27** | A helper Model, chosen by the key form and the helper variable, names the Session; it is not the Model of the conversation. | chunk-gw03y702.js: "ANTHROPIC_SMALL_FAST_MODEL:()=>tP"; research/register.md, the session-naming rows | in |
| **R28** | Settings restrict and reorder the Models a user can select: an allowlist and its match rule, a denylist, the enforced default, the picker's rows and per-platform Model ID overrides. | chunk-w5hzhzjk.js: "availableModels:()=>P(n()).optional().describe('Allowlist of models that users can select." | in |
| **R29** | When the account, a cloud platform or a gateway at the base URL cannot serve the selected Model or the Model family of an agent, the run falls back along the recorded ladder unless the fallback variables of f05/R36 turn the fallback off or `CLAUDE_CODE_SKIP_MODEL_ACCESS_MEMORY` its memory. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK:()=>FP"; changelog 2.1.352: "when an `ANTHROPIC_BASE_URL` gateway refuses the newest model; turns now move to the previous one" | in |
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
| **R56** | Internal switches of the Provider connection and sign-in that change no behaviour a user or a script can observe: the third-party default probes, request compression and incremental bodies, connection pooling and certificate repairs, the identity and email a host hands down, the credential store's folder, the mark of the vendor's runner for a Model that nobody chose, and the cost warning for an organization's billing roles. | chunk-gw03y702.js: "CLAUDE_CODE_3P_PROBE_WROTE_HAIKU_DEFAULT:()=>pP" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R57** | Requests to the Provider follow the proxy variables (`HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY` and their `CLAUDE_CODE_` forms), the extra CA certificates (`NODE_EXTRA_CA_CERTS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`, `CLAUDE_CODE_CERT_STORE`), the client certificate for mTLS and the proxy authentication helper (`proxyAuthHelper`). | chunk-w5hzhzjk.js: ",proxyAuthHelper:()=>n().optional().describe("Shell command that outputs a Proxy-Authorization header value (E" | in |
| **R58** | `/connect` saves an OpenCode Go personal API key in Ryuzi's DPAPI store and account removal or `/logout` deletes the selected key locally. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R59** | `/model` lists the available OpenCode Go text Models from `GET https://opencode.ai/inference/go/v1/models` under their own Provider. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R60** | A Turn on `opencode-go::<id>` streams through the API selected by the Model metadata among the four Ryuzi speaks (Chat Completions, Responses, Messages, GenerateContent), defaulting to Messages for Claude and Qwen and Chat Completions otherwise when metadata names no API. Interactions is not spoken yet: a Model that also declares one of the four uses it, and a Model that declares only Interactions is not offered. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R61** | OpenCode Go reports HTTP 401 as an authentication problem, 403 `EntitlementError` as a subscription problem and 429 as a limit with any reported wait. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R62** | `/usage` and `ryuzi usage` show the 5-hour, weekly and monthly meters of each connected Go account. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R63** | The live terminal lane names each Provider and Model and replays a Free scenario once on Go only after HTTP 429 `FreeUsageLimitError` with a lane key supplied. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R64** | `/connect` offers OpenCode account device sign-in for OpenCode Go and saves a protected grant for the selected organization. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R65** | OpenCode Go renews an expiring account grant under lock and persists the rotated pair before use. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R66** | Signing out of an OpenCode account removes only the selected Go grant locally and ends its access. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R67** | A revoked or expired OpenCode session stops dispatch and asks the user to reconnect through `/connect`. | none in the reference: Ryuzi's own (ADR 0084) | own: ADR 0084 |
| **R68** | The accounts of a Provider in `/connect` have the switch "When an account reaches its limit", off at first and saved for the user alone. With it on, a request of the conversation or of a sub-agent that is refused at its account's own limit goes out again on the next saved subscription of the same Provider, never on an API key and on an account's extra usage only when none is free, one line tells the move, and when all of them are used up the shell waits for the earliest reset and goes on by itself. Without a person nothing waits. With the switch and without, an error at an account's limit names the limit and its reset. | none in the reference: Ryuzi's own (ADR 0101) | own: ADR 0101 |
| **R69** | `customHeadersHelper` names a command whose printed JSON object of headers goes with the model requests; it runs again when its time is over or a request is refused, cannot set the credential and protocol headers, and a failure is told on stderr. | changelog 2.1.341: "a setting for a command that adds HTTP headers to model requests, for gateways"; strings 2.1.358: "customHeadersHelper failed: it printed an invalid HTTP header name or value" | in |
| **R70** | Before a conversation goes on with another account or key than the one it started on, the shell asks (leave, change the sign-in, go on in a copy, go on and do not ask again), and a print run stops before the request unless `--allow-account-switch`, `--fork-session` or `CLAUDE_CODE_DISABLE_ACCOUNT_DIALOG` lets it go on. | changelog 2.1.339: "Added a prompt in the terminal before a conversation continues on a different account"; changelog 2.1.341: "Changed `claude -p` to stop before continuing another account's or API key's session" | in; Deviates: ADR 0101 |
| **R71** | `lockedEffortLevel` in managed settings fixes the effort level, and no option, variable, panel or saved level changes it. | changelog 2.1.340: "Added `lockedEffortLevel` to managed settings, so admins can lock the effort level"; strings 2.1.358: "A client offers no other level." | in |
| **R72** | A Model with a known retirement date shows when it will be or was retired, and the advice to switch, where it is selected. | chunk-48dbct1s.js: "s=o.copy.isPast?"was retired on":"will be retired on""; changelog 2.1.353: "Added retirement warnings for Claude Opus 4.1" | in |

Acceptance examples:

- R1: Given a fresh profile and no credential, when `ryuzi auth status` runs, then stdout is two-space-indented JSON with `loggedIn: false` for each Provider, as `tests/fixtures/access/auth-status-no-key.json` records for the reference, and the exit status is the recorded one.
- R6: Given the shell, when `/login` is entered and Esc pressed before a choice, then the panel closes with "Login interrupted", nothing is saved and no request is sent (`tests/fixtures/access/login-menu-cancel-120x40.json`).
- R9: Given `ANTHROPIC_API_KEY` set at the first launch, when the user approves it, then the key is used and never written to the profile, and the next launch does not ask again.
- R14: Given no credential and a configured Model, when a prompt is submitted, then it is echoed and refused with the recorded line and no Provider request is sent.
- R24: Given a populated Session, when the user picks a Model of the same Provider in `/model` and confirms "Switch model?", then the next prompt goes to that Model and no history is sent before it.
- R50: Given a Session whose history went to Anthropic, when the user selects an OpenAI Model and declines the transfer, then the Active Model is unchanged and nothing is sent; when the user accepts, then nothing is sent until the next submitted prompt, which goes to OpenAI with the history.
- R49: Given two connected Providers that both list `m1` and neither active, when `ryuzi -p --model m1` runs, then the candidates are listed, the exit status is 1 and no inference request is sent.

- R58 and R59: Given a saved Free selection, when a user connects Go and reloads `/model`, then the picker separates identical IDs by Provider and Free remains selected.
- R60 and R61: Given a Qwen Model advertising `responses`, when its first prompt gets HTTP 403 `EntitlementError`, then the request used Responses and the user sees "OpenCode Go subscription required." without another dispatch.
- R62: Given a limited weekly meter, when the account refreshes, then both usage surfaces identify that window and its reset alongside the other two.
- R63: Given a Free limit on the second Turn and a lane key, when the test restarts, then the Go journal contains all three original prompts and the third uses a different Go Model.
- R64 and R65: Given two organizations and a scoped grant, when the user signs in and later refreshes, then the next request uses the rotated token for the selected organization.
- R66 and R67: Given a rejected refresh, when the user sees the reconnect instruction and logs out offline, then the other Go account remains saved and receives no Turn.
- R68: Given two saved Claude accounts, the switch on and three background agents, when the first account answers 429 at its weekly limit, then the agents go on with the second one and end with their results, and the transcript has one line, "work reached its weekly limit, which resets 30 Dec 02:00. Going on with home."; when the second one is used up too, then the running Turn says until when it waits, and goes on after the reset without a key.
- R69: Given a helper in the user's settings that prints `{"X-Gateway-Token":"abc"}`, when a print run sends its prompt to the Anthropic Provider, then the request carries that header, and a request to another Provider does not.
- R70: Given a Session of the account `work`, when `ryuzi -p -c --account personal` runs, then nothing is sent and the exit status is 1; with `--allow-account-switch` the prompt goes to `personal` in the same Session.

Notes on the rows:

- R1 to R8 and R22 to R25 carry `Deviates:` because Ryuzi serves several Providers where the reference serves one; the reference's own lines and frames stay wherever a single Provider is in use (ADR 0014, ADR 0035, ADR 0036, ADR 0061).
- R6, R24 and R25 also carry `Deviates: ADR 0013`, and each states the difference: the `/login` and `/model` records appear in the transcript as the reference shows them, but they are stored as non-turn events and never sent to a Provider, so a request after them differs from the reference's by their absence (D14).
- R43 withdraws commands only: ADR 0038 reports a hidden built-in that serves the vendor's hosted service, and names `/upgrade`, `/usage-credits` and `/rate-limit-options`; `/extra-usage`, `/pro-trial-expired`, `/low-priority` and `/limit-reset` are hidden built-ins of the same kind. The two settings R54 and R55 are behaviour of the client that a user signed in to a Claude subscription can reach, and no ADR withdraws them (D13).
- The stream-json records that these rows cause (`auth_status`, `system/model_fallback`, `system/per_turn_effort_changed` and the others) are F01's shapes (f01/R34, f01/R44). The control subtypes that set a Model, a thinking budget or a sign-in over the control protocol (`set_model`, `set_max_thinking_tokens`, `claude_authenticate` and the others) are F11's.
- The keybinding actions of the picker and the Effort panel (`modelPicker:*`, `effortSlider:*`, `chat:modelPicker`, `chat:fastMode`, `chat:thinkingToggle`) are F02's; R24, R33 and R34 own what they do.
- R70 carries `Deviates: ADR 0101`, because the switch of R68 is a standing yes between the saved subscriptions of one Provider, where the reference has one account at a time and always asks. An account of another Provider is R50's subject and is never let through by R70's options.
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
- The routing, access and consent rules of the root spec (product-parity, "Routing, access and consent") bind R46 to R53, R58 to R68 and R70.
- Live Provider proof starts on OpenCode Free with a Model chosen at run time (ADR 0080). Only the live terminal scenarios can replay on Go under R63 (ADR 0084). Separate subscription sign-in checks stop after login and one reply (ADR 0014, ADR 0017).

## Approaches considered

1. **One row per observable capability, with groups of variables and keys that share one behaviour in one row (chosen).** The surface list still names every item. The cloud-platform variables, for example, share R17.
2. One row per variable or key. Rejected: some 170 variables, most of them the credential chains of three cloud SDKs, would become rows that differ only in a name.
3. Leaving the Ryuzi-only behaviour out of the family spec, in ADRs only. Rejected: the index would then not count the work of the one intended difference, and a ledger could not show its state.

## Design

### Ownership in this family

- F04's root options are the ones whose effect is the Model, its effort, thinking or speed, the Provider's request headers, or sign-in: `--model`, `--effort`, `--thinking`, `--max-thinking-tokens`, `--fast-mode`, `--betas`, `--include-unsupported-models`, `--launch-model-request`, `--client-data-url`, `--allow-other-models`, `--advisor`, `--enable-auth-status`, `--host-auth-is-org-sign-in` and `--allow-account-switch`. `--fallback-model`, `--max-budget-usd` and `--task-budget` are F05's.
- The `auth` subcommand, its subcommands and their options, and `setup-token`, are F04's. The `gateway` subcommand (running the enterprise gateway) and the `xaa` subcommand (an MCP identity provider) are not: they belong to F14 and F11.
- Thinking mode and its budget belong to F04, beside effort, because they are request parameters of the Model; how thinking is shown (`--thinking-display`, `showThinkingSummaries`) is F05's thinking display.
- `/status` belongs to F04, because it reports the account and the Model; the other tabs of the Settings panel (`/config`) belong to F09.
- The vendor's plan, limit and credit commands belong to F04 (quota and usage), and are withdrawn (R43). `/privacy-settings`, `/passes` and `/access` (the verification programs of the account) are account services of the vendor that are not access, and belong to F14.
- Sign-in through an organization's cloud gateway belongs to F04 (R21); the gateway itself, its subcommand and its own variables (`CLAUDE_GATEWAY_*`) belong to F14.
- Model variables of sub-agents, background classifiers, workflows and auto mode (`CLAUDE_CODE_SUBAGENT_MODEL`, `CLAUDE_CODE_BG_CLASSIFIER_MODEL`, `CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL`, `CLAUDE_CODE_AUTO_MODE_MODEL` and the like) belong to the families of those features (F12, F08).

### OpenCode Go

[ADR 0084](../../adr/0084-add-opencode-go-and-fall-back-in-live-terminal-tests.md) adds the paid Provider `opencode-go`. The paths below start at `packages/` in OpenCode v2.5.1 (MIT), except for the Console pages under `services/site/src/docs/content/console/`. The secondary sources, read on 2026-12-20, are [Harnesses](https://opencode.ai/docs/console/harnesses/), [Go](https://opencode.ai/docs/console/go/) and [Inference](https://opencode.ai/docs/console/api/inference/). Harnesses allows paid and Go access from other clients. It warns that free chat Models can return 403 even with a key (`harnesses/index.mdx:6–19,81–104`). Console can translate across APIs. Ryuzi selects one native route per Model.

#### Access and removal (R58)

Under `/connect` choose OpenCode Go. Offer `OpenCode account` first and `API key` last. Enter a personal key created in OpenCode Console in the existing masked form. Cancel or reject blank input without saving. Save a labelled API-key account through Ryuzi's user-bound DPAPI store. A protection failure leaves the previous accounts intact. Never read another client's credentials, including OpenCode's `auth.json`. Neither `OPENCODE_API_KEY` nor the live test variable signs a user in.

Follow ADR 0061 for account activation and opening the picker. Keep the current usable Active Model until a selection changes it. Apply R50 before sending history, even between Free and Go. Remove the named account through `/connect` or `/logout opencode-go LABEL`. Without a label, `/logout opencode-go` removes only the account in use. Clear its access and any dependent Active Model, preserve the Session and leave other accounts untouched. No remote revocation.

OpenCode ranks Go separately and classifies its payer as Go (`app/src/providers/catalog/order.ts L1–6`, `app/src/providers/models/picker-sections.ts L82`, `app/src/providers/models/presets.ts L197`). Its login picker hides Go without an existing saved credential. Its key method reads a secret and calls `integration.connect.key` (`cli/src/commands/handlers/auth/login.ts L81–89,158–169`, `shared.ts L20–23,48–51` in that directory). Core stores a key value in its credential table (`core/src/integration.ts L801–819`, `core/src/credential.ts L200–216`). Ryuzi exposes Go from the first connection and keeps its own store.

#### OpenCode account (R64)

OpenCode signs in under `opencode` (`core/src/plugin/provider/opencode.ts L104–120,465–477`). The saved-key filter in the CLI concerns the separate `opencode-go` integration. It does not require a key before device login. The paths in this section are relative to `https://opencode.ai/console` (`core/src/console-access.ts L7–23`). Use `Accept: application/json`, JSON POST bodies and Ryuzi's User-Agent on every Console request. Never forward a grant through a redirect.

1. At login and once per Session when an OpenCode account becomes active, show ADR 0084's nonblocking terms and Extra Usage warning unless disabled. Send `POST /auth/device/code` with `{"client_id":"opencode-cli","supports_org_scope":true}`. Read `device_code`, `user_code`, `verification_uri_complete`, `expires_in` and `interval`. Resolve the link relative to the server with a trailing slash. Show the HTTPS Console link and user code only on the pending login screen. Ask the user to open the link and enter the code. Keep the device code private (`core/src/plugin/provider/opencode.ts L36–54,121–145,197–199,859–878`).
2. Wait `interval` seconds before each `POST /auth/device/token`. Send `client_id: "opencode-cli"`, `device_code` and `grant_type: "urn:ietf:params:oauth:grant-type:device_code"`. Read OAuth errors even on HTTP 400. Keep waiting on `authorization_pending`. On each `slow_down` add five seconds to all subsequent waits. Stop on cancellation, denial, device expiry or any other failure. Ignore late replies and leave existing accounts intact. Reject missing codes, nonpositive durations, unsafe links or incomplete token pairs (`core/src/plugin/provider/opencode.ts L795–818`). Enforcing the device's own deadline and HTTPS origin is Ryuzi's choice.
3. On success take `access_token`, `refresh_token`, positive `expires_in` seconds from receipt and optional nullable `org_id`. With `Authorization: Bearer <access_token>` fetch `GET /api/user` (id, email) and `GET /api/orgs` (array of id, name). Match a supplied org ID exactly. Otherwise take the first organization sorted by name then ID as in `core/src/plugin/provider/opencode.ts L820–857`. Report an unmatched ID or empty membership and stop. OpenCode permits no organization in the unscoped case. Ryuzi requires one for Go. Never try another organization for better access.
4. Check the selected organization's Go subscription before reading its config. A successful identity check alone proves no Go entitlement. The resolver takes the current connection's access token directly (`core/src/model-resolver.ts L527–542,341–346,456–477`). No request creates or fetches a Go key.
5. At login and on reload, send `GET /zen/go/v1/usage` at the Console server's origin, outside `/console`. Use `Accept: application/json`, Ryuzi's User-Agent, the same Bearer and `x-opencode-org-id: <selected id>`. Omit `x-org-id`. A 2xx confirms Go for that workspace (`core/src/usage-limits.ts`, `readGo` L149–185). On 403 stop before config or catalog discovery. At login say “No OpenCode Go subscription in the "<org name>" workspace. Approve the sign-in for the workspace that has Go, or connect with a key.” On reload show the missing grant. Treat a login 401 as incomplete sign-in and any other failure as Console unavailable.

   Then read `GET /api/v2/config` with the same Bearer and `x-org-id: <selected id>` (`core/src/plugin/provider/opencode.ts`, `fetchConfig` L590–621). The owner's second login proof on 2026-12-20 refuted the allow-list reading. OpenCode overlays `providers["opencode-go"].models` on the catalog (`core/src/config/plugin/provider.ts`, `integrate` L173–192 and `overlay` L222–290). At login and on reload, start with all usable text Models from R59's public catalog. Remove a Model only when its exact ID is a map key whose entry sets `"disabled": true`. Ignore `modelID` and other workspace settings. A config 404, an absent Go provider, an empty map or a non-object `models` keeps the whole catalog. If the workspace disables every usable Model, report no usable Go grant before dispatch. An empty public catalog remains a catalog error.

   On success save the pair, expiry, server, user ID, org ID and org name together as one labelled DPAPI grant. Discard the email. Follow the activation and consent rules of R58. Recheck access and config on account discovery and after refresh. Keep R67's config check on a challenge. Scope the allowed ID set to the account revision and org. Invalidate it on change or failure. Never import workspace settings, keys, code, instructions or endpoints.

The owner's login proof on 2026-12-20 refuted the config-only rule. Device approval succeeded for a Go subscriber and Ryuzi reported no usable grant. Use the fixed Go routes below. For signed-in inference copy only an advertised `x-opencode-org-id` or `x-org-id` matching the selected org from provider or Model headers. Reject a mismatch. Add neither by default. Config headers are overlays (`core/src/config/plugin/provider.ts L214–217`, `core/src/model.ts L265`, `core/src/model-resolver.ts L345`). The unconditional workspace header on Go **usage** is separate. Check the inference headers during the owner's next signed-in reply.

#### Renewal, sign-out and recovery (R65–R67)

- **R65.** Before authenticated work, including usage, refresh a grant expiring within five minutes. Under the account lock reread the revision and use a concurrent winner. POST JSON to `/auth/device/token` with `grant_type: "refresh_token"`, the saved `refresh_token` and `client_id: "opencode-cli"`. Commit both rotated tokens and the new expiry atomically before discovery. Keep the organization if `org_id` is absent or null. A new ID replaces the old binding and clears its name and cached access. Verify membership again before use. Persist a reconnect requirement across restart for that change. Block both inference and usage until a new device login. A transient failure or failed write stops the operation without replacing good data or changing payment method (`core/src/credential.ts L33–34`, `core/src/integration.ts L793–800`, `core/src/plugin/provider/opencode.ts L146–178`).
- **R66.** The same removal actions as R58 and `ryuzi auth logout opencode-go` delete that grant, its access and cached meters locally, even offline. Keep other accounts and the Session. Never select another account automatically. A late refresh cannot restore a removed or replaced grant. OpenCode registers no revoke method here (`core/src/integration.ts L841–858`, `core/src/plugin/provider/opencode.ts L104–181`).
- **R67.** Refresh HTTP 400 with `error: "invalid_grant"` or config HTTP 401 with `_tag: "Unauthorized"` means `OpencodeConsole.SignedOut`. Mark that revision signed out, stop renewal and dispatch, and show “Reconnect OpenCode Console to continue.” with `/connect` until a new device login succeeds. On a signed-in inference 401 or 403 recheck config once without resending the prompt. Keep R61's original refusal unless Console confirms a session problem. Config 403 with `_tag: "SsoRequired"` asks for SSO again. A timeout or untyped denial alone never revokes a grant (`core/src/plugin/provider/opencode.ts L57–65,84–102,153–156,538–565,597–609,662–674`).

#### Catalog and routing (R59, R60)

The Go base is `https://opencode.ai/inference/go`. The three text API bases and the SDK entrypoints come from `core/src/models-dev/snapshot.txt:1`, under `opencode-go.models.<id>.api`. The second Responses entrypoint comes from the public Go list of 2026-12-22 and has the same stateless defaults (`ai/src/providers/openai-compatible-responses.ts`, `ai/src/providers/open-responses-options.ts L7–10`). Core bundles this snapshot and refreshes the catalog from `https://models.opencode.ai/experimental/v2.0/api.json` with type and inclusion filters (`core/src/models-dev.ts L842–845,951–956,1055–1071`). The separate AI package builds its bundled `opencode` list from models.dev. Its literal `/inference` URLs are pay-as-you-go (`ai/script/catalog.ts L13–49`, `ai/src/providers/opencode.ts L24–56`). Never send a Go key there.

Ryuzi uses the public Go list directly. Send a keyless `GET /inference/go/v1/models` to `https://opencode.ai` on discovery and reload, with Ryuzi's User-Agent and no Session data (`go.mdx:202–225`, `api/models.mdx:156–196`). The earlier keyless GET on 2026-12-20 returned HTTP 200 and confirmed the list shape. It proves neither entitlement nor inference.

| Field | Meaning for Ryuzi |
|---|---|
| `object: "list"`, `data[]` | Preserve the order of the array. Each `object: "model"` carries `id`, `created`, `owned_by` and `name`. Display the name or ID. Use the exact nonblank `id` for selection and inference, never `canonical_id`. |
| `type`, `status`, `family`, `modalities.input/output` | Offer text chat. Skip deprecated, non-chat and non-text entries. List free entries (`-free` or zero input and output prices) like any other: the Go list carries them for subscribers (`go.mdx:163–165,368–371`). Keep sparse rows when optional metadata is missing. |
| `capabilities.tools.supported`, `capabilities.reasoning.effort`, `limit.context/input/output` | Respect advertised support and token limits. Do not infer capabilities from another Provider's same ID. |
| `cost.text.input.price`, `cost.text.output.price`, `go.monthly_usage` | Base prices per million tokens and separate monthly allowances keyed by plan (`go`, `go-plus`, `go-teams`). Keep missing values unknown. `go.training`, `go.zdr` and `go.limited_regions` describe policy. The allowances do not measure consumption. |
| `recommended_api`, `api.<protocol>.base_url`, `sdk.opencodeai`, `compatibility`, `capabilities` within each API | Prefer the recommended eligible entry, then the first eligible entry in declaration order. Respect per-API reasoning and token field names. |

Core decodes entries separately (`core/src/models-dev.ts L70–84,103–129,242–260,394–447`, `core/src/model.ts L288–298`). Match each protocol to the fixed Go base and path below. Reject a conflicting base or SDK. Never follow an arbitrary host, path or redirect with a key. Skip an explicitly unsupported route set. A supported `recommended_api` alone names the route when the API map is missing. Only if no API is declared, use Messages for a Claude or Qwen family or ID prefix (case insensitive), otherwise Chat Completions (`api/inference.mdx:54–88`). This owner default differs from the AI package's generic Chat default. Report an empty, invalid or unreachable list and refuse an unavailable ID before inference.

For a declared `api` map check the following pairs against `core/src/models-dev/snapshot.txt:1`. Base suffixes extend the Go base and SDK names extend `@opencode/ai/providers/`. A missing field takes the value in the table. No dynamic package loading.

| API | Base suffix | SDK |
|---|---|---|
| `chat-completions` | `/openai/v1` | `openai-compatible` |
| `responses` | `/openai/v1` | `openai/responses` or `openai-compatible/responses` |
| `messages` | `/anthropic/v1` | `anthropic` |
| `generate-content` | `/google/v1beta` | `google` |
| `interactions` | `/google/v1beta` | `google/interactions` |

For Chat use the chosen API's `compatibility.max_tokens_field` (`max_tokens` or `max_completion_tokens`) and `compatibility.reasoning_field` when present (`core/src/models-dev.ts L88–89,430–435`, `ai/src/protocols/openai-chat.ts L853–855`). Without an override use the protocol defaults. `reasoning_details` is a list of typed entries: show the text of its `reasoning.text` and `reasoning.summary` entries and never write text into it (`ai/src/protocols/openai-chat.ts L539–540,977–988`). Ryuzi does not keep the entries, so an earlier reply of such a Model returns without its reasoning.

#### Requests (R60)

Append the following paths to the Go base. POST JSON and read server-sent events. Paths in the last column are relative to `ai/src/protocols/`. For a personal key Core passes `apiKey` (`core/src/model-resolver.ts L328–346,456–459`). For personal keys, the source overrides the documentation's generic Bearer examples for Anthropic and Google. For an OpenCode account replace `<key>` with the current access token. Messages alone uses `Authorization: Bearer <access_token>` instead of `x-api-key` because the Anthropic SDK takes `authToken` for OAuth. Google still uses `x-goog-api-key` (`core/src/model-resolver.ts L456–477`, `ai/src/provider.ts L278–288`, `ai/src/providers/anthropic.ts L9–19`, `ai/src/providers/google.ts L24–34`). Send exactly one authentication header (`ai/src/route/auth.ts L139–149`, `ai/src/providers/opencode.ts L24–55`).

| API | Path | Header | Body and source |
|---|---|---|---|
| `chat-completions` | `/openai/v1/chat/completions` | `Authorization: Bearer <key>` | `model`, `messages`, `stream: true`, `stream_options.include_usage: true` unless disabled (`openai-compatible-chat.ts L9`, `openai-chat.ts L39,840–855`). |
| `responses` | `/openai/v1/responses` | `Authorization: Bearer <key>` | `model`, `input`, `stream: true`, `store: false`, include `reasoning.encrypted_content` (`openai-responses.ts L26,398–404`, `open-responses.ts L35,780–806`, `open-responses-channel.ts L150–161`, `ai/src/providers/open-responses-options.ts L7–10`). |
| `messages` | `/anthropic/v1/messages` | `x-api-key: <key>` | `model`, `messages`, `max_tokens`, `stream: true` (`anthropic-messages.ts L39,970–978,1568–1579`). |
| `generate-content` | `/google/v1beta/models/<id>:streamGenerateContent?alt=sse` | `x-goog-api-key: <key>` | `contents`, optional `systemInstruction` and `generationConfig` (`gemini.ts L438–452,871–875`). The docs show non-streaming `:generateContent`. |
| `interactions` (deferred: ticket 39, draft) | `/google/v1beta/interactions` | `x-goog-api-key: <key>` | `model`, `input`, `stream: true`, `store: false` (`google-interactions.ts L476–484,977`, `ai/src/providers/google/interactions.ts L1–6`). Only when selected by metadata. |

- The SDK bindings agree (`ai/src/providers/openai-compatible.ts L23`, `openai.ts L73–85`, `anthropic.ts L13–19`, `google.ts L24–34` in the same directory). Use the exact Model ID as a single safe path segment for Gemini.
- Send `Content-Type: application/json`. Core defaults Go to gzip. Set `Content-Encoding: gzip` only for a gzip body (`core/src/model-resolver.ts L304–324`, `ai/src/protocols/shared.ts L542–562`).
- Messages sends `anthropic-version: 2023-06-01` and `anthropic-beta: interleaved-thinking-2025-05-14`. Append only the feature betas triggered by the body (`ai/src/protocols/anthropic-messages.ts L1516–1578`, `ai/src/protocols/utils/claude-model.ts L3`). Compaction requests or replay add `compact-2026-01-12`. System output configuration adds `mid-conversation-output-config-2026-07-01`. System tool changes add `inline-tools-2026-09-15`. Speed adds `fast-mode-2026-02-01`. Enabled thinking with block binding adds `thinking-binding-controls-2026-08-01`. Go keeps the plain path because the Provider is `opencode-go` (`core/src/model-resolver.ts L257–259`).
- Use `User-Agent: ryuzi/<version>` and `x-opencode-client: ryuzi`. Set `x-opencode-project` and `x-opencode-session-id` to Ryuzi's opaque project and Session IDs. Put the same stable affinity value in `x-session-affinity`, `X-Session-Id` and `x-opencode-session`. Only a child sends `x-opencode-parent-session-id` and `x-parent-session-id` with its parent ID (`core/src/session/model-request.ts L497–511`). Keep wire identity in the Provider's module, with Ryuzi's prose and tools. Omit Free's public key, aliases, prompt markers and fingerprint (ADR 0017, ADR 0025, ADR 0071, ADR 0079).

#### Answers and usage (R61, R62)

Name OpenCode Go and the HTTP status in the shell and CLI. Keep structured error types distinct (`core/src/session/to-session-error.ts L55–67,141–166`, `go.mdx:317–322`).

- 401 means a missing or invalid key on key access or refused authentication on account access (R67). Direct the user to `/connect`. Missing local access stops dispatch before HTTP.
- For 403 with `error.type` equal to `EntitlementError`, show "OpenCode Go subscription required." when that is the reason. A different 403 is an access refusal without an invented subscription diagnosis.
- For 429 show the rate or usage limit. Preserve `GoUsageLimitError`, a supplied `limitName` and any safe wait or reset. Read `retry-after-ms` before `Retry-After` (seconds or HTTP date, `ai/src/route/executor.ts L56–69`). Never invent a wait.

Report only safe details. Never dump a raw body, headers or credential fragments. No refusal changes the saved key or silently changes billing, enables Extra Usage or selects Free.

For signed-in usage follow OpenCode's Console reader. It requires an `opencode` connection with `metadata.orgID`. It sends `GET https://opencode.ai/zen/go/v1/usage` with `Accept: application/json`, `Authorization: Bearer <access_token>` and `x-opencode-org-id`, and treats 403 as absent (`core/src/usage-limits.ts L35–46,148–183`). On this 403 clear any saved reading and show unavailable for the selected organization. Preserve an explicit entitlement reason under R61. Its key-only integration supplies no such workspace ID (`core/src/plugin/models-dev.ts L49–60`, `core/src/integration.ts L810–818`). There is no corresponding personal-key-only request in that reader. For this case follow the key example shipped in `go.mdx:286–322`. Send `GET https://opencode.ai/inference/go/v1/usage` with `Accept: application/json`, `Authorization: Bearer <key>` and Ryuzi's User-Agent. Omit the org header and surface refusals under R61. Never probe both endpoints.

Read `usage.rolling` (5 hours), `usage.weekly` and `usage.monthly` in that order (`core/src/usage-limits.ts L98–103,171–187`, `app/src/usage/limits.ts L129–149`). Each has `status` (`ok` or `rate-limited`), `percent` used (0–100) and ISO 8601 `resetsAt`. Mark each limited window even if its percent is below 100. Include Go personal keys in the subscription usage list. Show all three on the Usage tab and in `ryuzi usage`, including `ryuzi usage opencode-go --account LABEL`. Use ADR 0060's shared `AccountUsage` renderer. Head each block `OpenCode Go subscription · LABEL` without an active mark. Floor percentages in text, keep the existing two-decimal JSON precision and show reset dates. Show `Limit reached.` under each limited window. Refresh off the drawing thread. No Go reset credits. Other failed or malformed reads keep only that account revision's last reading marked stale, or show unavailable. Never show a fabricated zero.

Keep `--json` as an array of `provider`, `label`, `active`, `windows` objects. Name the three windows `OpenCode Go 5 hour`, `OpenCode Go weekly`, `OpenCode Go monthly`. Supply `usedPercent`, `remainingPercent` (100 minus used) and `resetsAt` in UTC. Exclude stale and expired windows.

#### Live terminal proof (R63)

Keep ADR 0080's Free catalog order and format preferences. Only a final Free inference HTTP 429 whose structured error type is `FreeUsageLimitError` qualifies, on any Turn. Message text alone, a generic 429, a 403, a catalog failure or a timeout cannot qualify. Report the refusal and wait. If `RYUZI_LIVE_OPENCODE_GO_KEY` is absent or blank, fail without contacting Go. Pass the owner's key only in memory to the replay. Stop the Free run at the refused Turn. Use a typed test result for the HTTP status and normalized refusal code. Never infer eligibility from rendered text. The terminal harness serializes environment overrides. Inherit only by variable name for the replay child. Keep values out of arguments, steps, scenario files, captures, journals and subprocesses launched by tools. Never use the credential store, another application or a normal sign-in variable for the lane.

Fetch the Go list at that point. Consider only the selected R60 route of each priced, eligible Model. Prefer the requested format even if only a larger Model matches. Within that pool (or all priced Models if none match), prefer small Models. Case-fold family and ID tokens. Use Core's small families (`gpt-luna`, `gemini-flash-lite`, `gemini-flash`, `claude-haiku`, `core/src/model.ts L377–388`) and Flash, Mini, Lite, Haiku or Small family or ID tokens. Rank by the sum of the two nonnegative base token prices, breaking ties in catalog order. Skip unknown prices and free Models (a sum of zero) for live spending. Exclude the first ID when choosing the switch target.

Restart once in a clean profile and Session with the identical prompts, including the full three-prompt sequence on Models A, A, B. Never forward Free replies. Preserve screen and journal checks. Print each attempted Provider, Model and format, including missing formats. Fail with both causes if Go lacks enough eligible Models or fails. This exception belongs only to `apps/cli/tests/terminal_live.rs`. The other live callers and product routing remain unchanged.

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

- The seams are those of the root spec. AS1 for `auth`, `setup-token` and print mode's `--model` and `--effort`. AS2 on conhost for the Login panel, the picker, the Effort panel, `/status` and `/usage` (ADR 0001). AS3 with recording Provider endpoints for the destination, the exact Model ID, consent and non-dispatch (R22, R49, R50). AS6 for the protected store under DPAPI (R15) and for the live Model switch on Free or the authorized Go replay (R47, R63, ADR 0080, ADR 0084).
- Prove R68 offline with one loopback Provider for each account and a clock the test sets: AS2 for the switch, the line and the pause, AS1 for print mode, and unit tests in the engine for the order, two refusals at once and a reset that proves wrong.
- Prove R58 to R62 and R64 to R67 offline with isolated profiles and synthetic credentials. Use Windows DPAPI for the store and loopback for discovery, requests, replies and meters. Prove both branches of R63 offline before an owner-authorized live batch. Record which Provider and Models actually ran. A Free success alone leaves live Go unverified.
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
| D15 | Offer a separate Go Provider with a personal key or account device sign-in and replay a refused live terminal scenario only on the owner's opt-in (R58 to R67, ADR 0084) | explicit paid opt-in or fail on Free | explicit paid opt-in | owner, 2026-12-20 |
| D16 | Use the personal-key usage endpoint because the Console reader requires workspace metadata. Preserve the existing CLI JSON shape and show limited status in the text views | key-only endpoint or require Console login | key-only endpoint | agent's call |
| D17 | Keep the catalog keyless, fix each API to the Go origin, list free rows and exclude unsupported ones. Paid live proof (R63) still picks a priced Model | public listing or account-filtered listing; free rows listed or left out | public listing, free rows listed | agent's call (listing), owner, 2026-12-22 (free rows) |
| D18 | Restart the entire live scenario to preserve consent. Use small-family hints and equal input and output weights to compare base prices, with catalog order for ties | fresh Session or transfer prior replies | fresh Session | agent's call |
| D19 | Use OpenCode's device client ID only for Go, with local removal and the subscription warning of ADR 0084 | device login alongside keys or keys only | both | owner, 2026-12-20 (device login), agent's call (warning and removal) |
| D20 | Require org membership and intersect the Console Go grant with the public list. Reconnect on a changed organization. Restrict links and wire headers to the documented contract | bound grant or unrestricted config | bound grant | agent's call |
| D21 | Split the routing proof by protocol, require a typed refusal and inherit the live key by name only | separate protocol tests or one combined change | separate tests | agent's call |
| D22 | Use the effective Model ID from Console, drop stale usage on lost entitlement and rank by selected format before size | require exact access and format or accept any public Model | exact access and format preference | agent's call |
| D23 | One switch for each Provider, a setting of the user alone, lets a limit move the conversation and its sub-agents to the other saved accounts there, and lets the shell wait when all are used up (R68, ADR 0101) | a switch in `/connect`; a Combo behind the scenes; fail and name the reset | a switch in `/connect` | owner, 2026-12-27 (switch, message and pause), agent's call (the rest) |
| D24 | R12 deviates in one point: a configuration profile of the type `user_oauth` holds a token that the reference's own sign-in stored, and Ryuzi reads no other application's stored sign-in (ADR 0014), so such a profile is refused with a message | deviate; read the token | deviate | agent's call |
| D25 | The capabilities that the reference added from 2.1.339 to 2.1.358, and one of 2.1.337 that no row held, get rows of their own: R69 (headers from a command), R70 (the question before a conversation goes on with another account), R71 (the locked effort level) and R72 (retirement warnings) (product-parity/D50) | four rows; more words in R40, R50, R37 and R29 | four rows | agent's call |
| D26 | R70 is offered for every Provider. Its options are a yes for another account of the same Provider only, and the saved accounts that the switch of ADR 0101 joins are not asked about | every Provider; Anthropic alone | every Provider | agent's call |
| D27 | The dates of R72 come from a table in the Anthropic Provider, because no listing gives them. The table names no Model that the user did not name and changes no request, so ADR 0001 does not bar it, as the tables of windows, output limits and effort levels show | a table; no warning | a table | agent's call |
| D28 | Five rows follow the changelog and the reading of 2027-01-01: R3 (`login` and `logout` as a command), R21 (company sign-in, deferred with the gateway), R26 (the capabilities variables and `ANTHROPIC_DEFAULT_MODEL`), R29 (a gateway and an agent's Model family step down too) and R56 (two more internal variables) | change the rows; new rows | change the rows | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 28).

## Out of scope

- The stream-json record shapes (F01) and the control protocol subtypes (F11).
- General retry policy, rate limits, the overload fallback and budgets (F05). F04 owns Go's refusal messages and the live terminal test rule.
- The keybinding actions of the picker and the panels (F02).
- The vendor's hosted gateway, privacy settings and referral passes (F14).

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0010](../../adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md), [0013](../../adr/0013-command-records-are-not-turns.md), [0014](../../adr/0014-providers-and-subscription-login.md), [0017](../../adr/0017-live-proof-against-a-local-ollama-server.md), [0018](../../adr/0018-show-the-model-origin-with-the-active-model.md), [0020](../../adr/0020-require-a-configured-model-in-print-mode.md), [0035](../../adr/0035-log-out-of-the-active-provider-only.md), [0036](../../adr/0036-one-model-resolver-for-print-and-interactive-modes.md), [0038](../../adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), [0060](../../adr/0060-show-subscription-quota-and-reset-credits-in-usage.md), [0061](../../adr/0061-open-provider-access-and-model-selection-from-two-commands.md), [0062](../../adr/0062-pass-over-a-refused-account-and-remember-a-confirmed-limit-in-a-combo.md), [0069](../../adr/0069-revoke-a-chatgpt-subscription-sign-in-at-logout-and-always-delete-locally.md), [0080](../../adr/0080-run-live-proof-on-opencode-free.md), [0084](../../adr/0084-add-opencode-go-and-fall-back-in-live-terminal-tests.md)
