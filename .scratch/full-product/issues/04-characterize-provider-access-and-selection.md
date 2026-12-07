# C04: Characterize Provider access and selection

ID: C04

Status: ready-for-agent

Milestone: M0

Families: F04

Seams: S3, S6

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for the offline access and selection entries 1–8 below; 76904eaa72402497252c275bcaf5f0f3472d79a1 for entries 9–15; 3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9 for entries 16–21 and the wave 4 restatement of entry 13. Account states and later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Compare access status, cancelled login and model discovery in empty vs populated Sessions.

- [x] Record access vs selection separately. Mark multi-provider differences against the [parity decision](../../../docs/adr/0001-parity-contract.md); never submit a real key to a fixture. Done for an API key profile without an account, offline, on Windows: access in `fixtures/access/`, selection in `fixtures/selection/`. Each fixture's `multiProvider` field names its difference.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [ ] Measure the access states that need a real account: a signed-in Claude account, a key stored by a completed Console login, and organization restrictions on login methods or models. Blocked by: authorized real accounts, which the probe rules exclude (no real credentials; see "To open M2" in the wave 1 report).
- [x] Measure two states this offline profile can reach: `auth logout` with no stored credential (entry 9), and `/model` in a populated session opened after the prompt cache has gone cold (entry 11). Wave 3 also measured the purpose of the `CONNECT` attempts (entry 10), `s` and the effort keys in the picker (entries 12 and 13), and interactive `--model` and `ANTHROPIC_MODEL` (entries 14 and 15).
- [x] Wave 4: restate the effort fixture's times from the composer's first frame (entry 13); separate each `claude-haiku-5-5` occurrence into a helper request or a selected model by the key form (entry 16); measure effort keys on a non-default entry, `s` after the effort was changed, `/effort`, a relaunch after a save, and a save while the start-up notice is shown (entries 17 to 21).
- [x] Wave 7: measure the environment-key approval and relaunches (entry 22), a relaunch after `s` (entry 23), the remaining `/effort` arguments and panel keys with Ultracode (entry 24), a save at an unsupported level (entry 25), unknown, provider-qualified and alias model values (entry 26), interactive `/status` and `/logout` (entry 27), the helper model under its variables and a token (entry 28), and `auth` with a token or an `apiKeyHelper` (entry 29). The F04 register proposal is under [F04 register proposal (wave 7)](#f04-register-proposal-wave-7).

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- The comparator is the pinned build. Its hash was checked before the first probe and after the last.
- Each run used new profile, home, app data and `TEMP` directories under a probe root outside the account's home directory. No directory between that root and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The home directory is the workspace's parent.
- The environment was built from scratch. It had:
  - minimal `PATH` without git;
  - `NO_COLOR=1`;
  - telemetry, nonessential traffic and the autoupdater off;
  - `HTTPS_PROXY` and `HTTP_PROXY` at `http://127.0.0.1:9`, with `NO_PROXY=127.0.0.1,localhost`.
- Keys were fresh random dummies. No real credential was used, and nothing was sent beyond loopback.
- A loopback guard held 127.0.0.1:9 during each launch. It logged each request line with its client process and answered 403 without forwarding.
  - This differs from the earlier probes, where that address refused connections. Other agents' responders held the port between launches, so each launch waited until the guard could bind it.
  - The comparator's process tree had its TCP endpoints sampled every 25 ms. No sample showed an endpoint beyond loopback in any run.
- After each run, the Windows Credential Manager was searched for entries whose target starts with the profile's service name. None was found, so none was removed.
- Print-mode and `auth` cases were piped, with stdin at EOF. Print-mode cases also set `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` and pointed the base URL at the [loopback mock](../../../tools/mock-provider/README.md).
- Interactive cases ran in conpty-capture from C02 on the inbox Windows pseudo console (conhost) at 120x40, with `WT_SESSION` set. They are not Windows Terminal.
  - The profile was seeded with completed onboarding for this version, the dummy key approved and the empty workspace trusted. User settings held only `{"theme": "auto"}`.
  - The base URL pointed at the loopback mock, which answers `Mock reply.`.
  - Row 35, the footer suffix and `.claude.json` backups follow the C03 [timed effects](03-characterize-command-and-mention-discovery.md#timed-effects) and were left out of the comparison.
- Every entry was run twice in separate fresh profiles, and the runs agreed on every compared value. Pilot runs are kept in the evidence and named in each fixture's `coverage`.
- Raw captures and the probe drivers are stored outside the repository under each evidence ID.
- Evidence hygiene (wave 2 report, finding 3), settled by [ADR 0011](../../../docs/adr/0011-tools-clearances-records-and-raw-captures.md) (D9): the D9 redaction pass of 2026-12-06, done under owner delegation and ratified at wave-3 integration, replaced the machine host name in the profile and session files of the wave-2 directories `b385672f`, `d78c4f44` and `8e996f5c` with `<host>`, and the real-profile search terms in `_driver/c04common.py` of `0e2d3a4f`, `5768873e`, `5780e890`, `57e29576`, `8e996f5c`, `b385672f`, `d78c4f44` and `fe3849e1` with `<profile-term>`. Each of those directories has a dated `REDACTIONS.md` listing the changes. The wave-3 directories redact the host name and keep their search terms outside the evidence.

Entries 9 to 15 (wave 3) differ in these ways:

- The proxy address was `http://127.0.0.1:19130`, held by this task's own guard for the whole batch, so no launch had to wait for the port.
- Before and after each run, the Windows Credential Manager target names were listed (names and types only). A run would delete only targets it added under its profile's service name; none was added or removed.
- Entry 10 replaced the refusing guard with a TLS-terminating one (see that entry). The probe CA was trusted only by the comparator, through `NODE_EXTRA_CA_CERTS`; nothing was forwarded upstream.
- The probe driver of the first batch tracked processes by ID and, through a reused ID, killed one of its own comparator runs (the effort pilot). It was stopped and replaced by one that compares process creation times and never kills. Four long runs it had started (two each of the cold and warm-then-cold cases of entry 11) were completed by the same capture harness and a finisher. Their endpoint sampling covers only the time after the finisher started, 268 to 277 s after launch, and their credential check was by service name. The compared runs of entry 11 are two later runs with the fixed driver.

Entries 16 to 21 (wave 4) differ in these ways:

- The proxy address was `http://127.0.0.1:19150`, held by this task's own refusing guard for each batch. The guard logged no request from a comparator process.
- Each run used a new probe root outside the account's home directory, checked for `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` and `.git` up to the drive root before each batch. Interactive cases set `WT_SESSION`, `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL=1` and `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`. The seeded `settings.json` was `{"theme": "auto"}` with two-space indentation and CRLF.
- The Credential Manager target names were compared before and after each launch (names only); no target was added or removed. The driver compares process creation times and killed nothing.
- Times are stated from the composer's first frame: the first output chunk that draws the composer (a full-width rule, then `❯`). It carries the start-up effort notice and is the frame the boot-write rule counts from. In every capture of this wave, and in the eleven earlier effort captures re-read for entry 13, it was the chunk at raw offset 181; the analysis is evidence `9f0046b3-c1e5-4051-8417-56bbd5798a77`.
- Entry 16 varied the dummy key's form; every other entry, and every earlier C04 driver, used `sk-ant-api03-…`.
- Entry 21 did not wait for the screen to settle between keys.

Entries 22 and later (wave 7) differ in these ways:

- The proxy address was `http://127.0.0.1:19140`, held by this task's own guard for each batch. The probe root was checked for `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` and `.git` up to the drive root before each batch.
- Entry 22 runs the first-run onboarding, which needs its two reachability checks answered (the negative path of `first-run-120x40.json`). For that batch the guard answered `CONNECT` to `api.anthropic.com:443` and `platform.claude.com:443`, terminated TLS with leaves from a probe CA that only the comparator trusted (`NODE_EXTRA_CA_CERTS`), answered `GET /api/hello` and `GET /v1/oauth/hello` with 200 `ok` and every other request with 403, and forwarded nothing. Every other batch used the refusing guard of wave 4.
- Interactive cases set `WT_SESSION`, `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL=1` and `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`. The seeded `settings.json` was `{"theme": "auto"}`.
- Requests were recorded with the shape of each credential header (scheme, length, form and which supplied dummy it equals), never the value. Credential Manager target names were compared before and after each launch (names only).
- A pilot of entry 22 selected a login method by mistake and opened the system browser; see the wave 7 comment.

### Access

1. **`auth status` without a credential.** [auth-status-no-key](../../../fixtures/access/auth-status-no-key.json), evidence `5768873e-dbbf-43a3-aaae-a30213185fe5`.
   - Invocation: `auth status`, piped, without a key or base URL.
   - Observed: two-space-indented JSON on stdout, with `loggedIn: false`, `authMethod: "none"`, `apiProvider: "firstParty"`, `analyticsDisabled`, the projects and configuration directories, `loginExpiresAt: null` and `consoleProfileSignInOffered: true`. Stderr is empty and the exit status is 1.
   - Observed: the profile gets `.claude.json` and one backup. Nothing else is written, and no request or proxy attempt is made.
   - Negative path: this is the negative path of entry 2.
2. **`auth status` with an environment key.** [auth-status-env-key](../../../fixtures/access/auth-status-env-key.json), evidence `0e2d3a4f-74eb-4f71-8929-722b702a1f20`.
   - Invocation: `auth status` with a dummy `ANTHROPIC_API_KEY`.
   - Observed: the same JSON with `loggedIn: true`, `authMethod: "api_key"` and a final `apiKeySource: "ANTHROPIC_API_KEY"`. Exit 0.
   - Observed: no part of the key is printed, and the key is not written to the profile or the credential store.
   - Observed: two `CONNECT api.anthropic.com:443` attempts went to the proxy in each run and got 403. The output did not wait for them. Their purpose was identified in wave 3 (entry 10).
   - The count is not contractual: across the four keyed runs here and in entry 3 it was 2, 2, 2 and 3, and the third came near process exit.
   - Negative path: entry 1.
3. **`auth status --text`.** [auth-status-text](../../../fixtures/access/auth-status-text.json), evidence `fe3849e1-2c18-4d6c-8f56-cbca48d7e7d1`.
   - Invocation: `auth status --text` without and with the dummy key.
   - Observed, no key: `Proxy: http://127.0.0.1:9`, then `Not logged in. Run claude auth login to authenticate.`. Exit 1.
   - Observed, with the key: `API key: ANTHROPIC_API_KEY`, then the Proxy line. Exit 0, with the same proxy attempts as entry 2 (2 and 3 in the two runs).
   - The Proxy line comes from the proxy environment.
   - Negative path: the no-key case.
4. **`/login` cancelled before a selection.** [login-menu-cancel-120x40](../../../fixtures/access/login-menu-cancel-120x40.json), evidence `8e996f5c-5c7d-4573-9be5-a11656dd72ee`.
   - Invocation: `/login` with Enter in a trusted workspace; Down ×3 and Up ×3; then Esc.
   - Observed: a Login panel replaces the composer, with "Select login method:" and three options:
     - a Claude account with subscription;
     - an Anthropic Console account;
     - a 3rd-party platform (Bedrock, Microsoft Foundry, Google Vertex AI).
   - Observed: the first option is focused, marked only by `❯`. Up and Down wrap at both ends.
   - Observed: Esc closes the panel and adds `❯ /login` and `⎿  Login interrupted` to the transcript. The empty composer gets focus.
   - Observed: the session file records the command and its result as user-role records. `settings.json` is unchanged. There is no request, no proxy attempt, no connection beyond loopback and no credential entry.
   - Negative path: this whole entry is the cancel path. No method was selected, because a selection starts a browser or OAuth flow.

Measured in wave 3:

9. **`auth logout` with no stored credential.** [auth-logout-no-credential](../../../fixtures/access/auth-logout-no-credential.json), evidence `91ea82dd-b939-41fa-a8cf-c167492f0f6f`.
   - Invocation: `auth logout`, piped with stdin at EOF, in four cases: an empty profile without a key, the same with a dummy `ANTHROPIC_API_KEY`, a seeded profile (onboarding done, key tail approved, workspace trusted, no credential) without a key, and `auth logout --json` without a key.
   - Observed: `Successfully logged out from your Anthropic account.` and LF on stdout; with `--json`, `{"message":"Successfully logged out from your Anthropic account."}` and LF. Empty stderr, exit 0, about 0.3 s.
   - Observed: an empty profile gets `.claude.json` (the same keys as `auth status` without a key) and one backup. The environment key is not recorded.
   - Observed: in the seeded profile, logout keeps onboarding, the approved key tail and the trusted workspace. The backup is a byte copy of the seeded `.claude.json`, and `settings.json` is not rewritten.
   - Observed: no Credential Manager target with the profile's service name before or after, and no target added or removed.
   - Observed: without a key, no proxy attempt. With the key, four `CONNECT api.anthropic.com:443` attempts in two pairs about 60 ms apart, each answered 403; the output does not wait for them (entry 10 identifies them).
   - Negative path: none reachable offline. With nothing stored, logout still reports success. `Couldn't log out: …` with exit 1, when the configuration cannot be saved, is static reading only.
   - Logout with a stored OAuth credential or a stored key needs a real account; it stays under the blocked checkbox above.
10. **Purpose of the `CONNECT` attempts.** [auth-status-connect-purpose](../../../fixtures/access/auth-status-connect-purpose.json), evidence `549f9f72-77f9-4dbb-8e96-73bda4656476`.
    - Invocation: `auth status`, `auth status --text` and `auth logout`, piped, with a dummy `ANTHROPIC_API_KEY` and no base URL.
    - Preconditions: the guard at 127.0.0.1:19130 answered `CONNECT` with 200 and completed TLS itself, with a leaf for `api.anthropic.com` from a probe CA made for this run. It logged each inner request, answered it 403 with an empty body and never dialed out. The probe CA reached only the comparator, through `NODE_EXTRA_CA_CERTS`.
    - Observed: two connections at start, each with TLS 1.3 and one request. One is `GET /api/claude_code/settings`; the other is `GET /api/claude_code/policy_limits`. Both are HTTP/1.1 to host `api.anthropic.com`, with no body.
    - Observed, header names in order:
      - settings: Accept, x-api-key, User-Agent, Cache-Control, Pragma, Accept-Encoding, Host, Connection;
      - policy limits: Accept, User-Agent, Cache-Control, Pragma, anthropic-client-capabilities, x-api-key, Accept-Encoding, Host, Connection.
    - Observed: `x-api-key` carries the environment key (same length and prefix; the value was masked in the log). User-Agent is `claude-code/2.1.337`, and `anthropic-client-capabilities` is `computer_use_apps_v1`.
    - Observed: the 403 answers change nothing visible. Stdout, stderr, exit status and profile effects are those of entries 2, 3 and 9. With `NODE_EXTRA_CA_CERTS` set, `--text` adds `Additional CA cert(s): <path>` after the Proxy line.
    - Observed: logout repeats the same pair about 60 ms later. In the `--text` runs, a third connection opened then and closed before sending a request line.
    - This matches the interactive `/status` rows `Managed settings (remote)` and `Organization policy`, which say "not fetched" when a custom `ANTHROPIC_BASE_URL` is set. With the base URL at the mock, no interactive run in this wave made a `CONNECT` attempt.
    - Negative path: without a key, no attempt is made (entry 1).
    - Unmeasured: what a 200 response holds and how it changes settings or policy, and whether the second pair is a retry after the 403. Nothing was forwarded upstream.

Measured in wave 7:

22. **Approving an environment key, and relaunching.** [api-key-approval-relaunch-120x40](../../../fixtures/access/api-key-approval-relaunch-120x40.json), evidence `7f4469cd-9096-4a6a-b63e-a61f2a34e6ca`.
    - Invocation: launch 1 is a first run with a dummy `ANTHROPIC_API_KEY` (`sk-ant-api03-…`, 105 characters) and nothing seeded: Enter on the theme, then Yes (Up, Enter) or No (Enter) on "Do you want to use this API key?". After Yes: Security notes, trust, one prompt and Ctrl+C twice. After No: Esc, then Ctrl+C twice. Launch 2 reuses the profile with the same key, a new dummy key of the same form, or no key, and answers any dialog with Yes, or with No in case "yes, changed key declined"; then one prompt or, if the onboarding restarts, Ctrl+C twice.
    - Preconditions: interactive, 120x40, the base URL at the loopback mock, the reachability guard above.
    - Observed: after the theme, the onboarding shows `Detected a custom API key in your environment`, `ANTHROPIC_API_KEY: sk-ant-...` and the key's last 20 characters, the question, `Yes` and `❯ No (recommended)`, and `Enter to confirm · Esc to cancel`. No is focused.
    - Observed: the answer is stored as the key's last 20 characters in `customApiKeyResponses.approved` or `.rejected` in `.claude.json`. The key is never written; `settings.json` holds only the theme.
    - Observed, Yes: the onboarding skips its login step. Each prompt sends a session-naming request to `claude-haiku-5-5` and the turn to `claude-opus-5-5`, both with `x-api-key` equal to the environment key and no `Authorization`. Exit 0.
    - Observed, relaunch: the same key is not asked about again and is used. A changed key is asked about again before the composer, in a dialog drawn from row 1 without the welcome art; Yes appends its tail to `approved`, and the new key is sent. No appends it to `rejected`; the prompt then shows `⎿  Not logged in · Please run /login` and `ANTHROPIC_API_KEY not used here · turn on "Use custom API key" in /config`, and no request is made, although the old key's tail stays approved. With the key removed, nothing is asked, the header still says `API Usage Billing`, and the prompt shows `Not logged in · Please run /login` without the second line.
    - Observed, No at the first run: the login-method list of the onboarding appears at once (`Select login method:` with the account, Console and 3rd-party options). Esc does not leave it, and nothing offers to continue without a login. Ctrl+C shows `Press Ctrl-C again to exit` for under a second; a second Ctrl+C within that time exits with status 1 and prints nothing. The onboarding stays incomplete: `.claude.json` has `customApiKeyResponses` but no `hasCompletedOnboarding` and no project entry.
    - Observed, relaunch after No: the onboarding restarts at the theme. With the same key or no key, the login-method list follows at once, with no dialog; with a changed key, the dialog is asked again, and No appends the new tail to `rejected`. Exit 1 each time, with no model request.
    - Observed: every launch that ran the onboarding made the two reachability checks and nothing else through the proxy; launches after completed onboarding made none. No launch added or removed a Credential Manager target or connected beyond loopback (the pilot below aside).
    - Negative path: No, a removed key and a changed key that is declined.
    - Unsafe input: Enter, Space or a digit on the login-method list starts a sign-in that opens the browser; no compared run sends them.
    - Unmeasured: Esc on the approval dialog, the "Use custom API key" setting in `/config`, and the first run with the key in a settings file instead of the environment.
27. **Interactive `/status` and `/logout`.** [status-and-logout-interactive-120x40](../../../fixtures/access/status-and-logout-interactive-120x40.json), evidence `333b4f01-4c0e-4acd-9c24-b9bbba3275be`.
    - Invocation: a seeded profile with an approved environment key, or with no credential. Launch 1: `/status`, Esc, `/logout`. Launch 2: the same profile and key, watched for 8 s.
    - Observed: `/status` shows `Auth token: none` and, only with the key, `API key: ANTHROPIC_API_KEY`; `Model: Default (claude-opus-5-5)`. The header says `API Usage Billing` in both cases.
    - Observed: `/logout` clears the screen, prints `Successfully logged out from your Anthropic account.` and exits with status 0, with or without a credential. It removes `customApiKeyResponses`, sets `hasCompletedOnboarding` to false and adds `hasAvailableSubscription: false` and `subscriptionNoticeCount: 0` to `.claude.json`. The trusted workspace and `settings.json` are kept. No Credential Manager target is added or removed.
    - Observed, launch 2: the onboarding starts again. Its reachability checks went to the refusing guard, so it showed `Unable to connect to Anthropic services` and `Failed to connect to api.anthropic.com: ERR_PROXY_TUNNEL`, and exited with status 1.
    - Negative path: no credential; logout still succeeds.
    - Differs from `auth logout` (entry 9), which keeps onboarding and the approved key tail.
    - Unmeasured: launch 2 with the reachability checks answered, and `/logout` with a stored credential (account states, blocked).
29. **`auth status` and `auth logout` with a token, an `apiKeyHelper`, or both a key and a helper.** [auth-token-and-key-helper](../../../fixtures/access/auth-token-and-key-helper.json), evidence `03ede2a6-4259-424a-8b70-f12c675b8ee3`; the key-and-helper case re-measured in `6338283a-826e-4835-a9d4-417030facf0b`.
    - Invocation: `auth status`, `auth status --text` and `auth logout`, piped with stdin at EOF and no base URL. The three cases are a dummy `ANTHROPIC_AUTH_TOKEN`; user settings with `apiKeyHelper` naming a counting batch file outside the workspace; and that setting plus a dummy `ANTHROPIC_API_KEY`.
    - Observed, token: `authMethod: "oauth_token"` with no `apiKeySource`; `--text` prints `Auth token: ANTHROPIC_AUTH_TOKEN`. No proxy attempt.
    - Observed, helper: `authMethod: "api_key_helper"`, `apiKeySource: "apiKeyHelper"`; `--text` prints `Auth token: apiKeyHelper`. No proxy attempt.
    - Observed, key and helper: `authMethod: "api_key_helper"` but `apiKeySource: "ANTHROPIC_API_KEY"`; `--text` prints `Auth token: apiKeyHelper` and `API key: ANTHROPIC_API_KEY`. The remote settings attempts of entry 10 follow, all refused: 2 for JSON status and 4 for logout. `--text` can make a third attempt just before exit, so it logs 2 or 3: in the re-measurement, the third came 61–69 ms after the first two in 6 of 10 runs (not compared).
    - Observed: every status exits 0 with empty stderr. Every logout prints `Successfully logged out from your Anthropic account.` and exits 0. The helper never ran, and logout leaves the helper setting byte for byte. No Credential Manager target is added or removed, and nothing beyond loopback is contacted. No output contains any part of the token or a key. The process ran 0.23–0.32 s (not compared).
    - Negative path: no credential (entries 1 and 9).
    - Unmeasured: which key a request carries when both an environment key and a helper are set, and running the helper (static reading: through the shell, gated on trust).

### Selection

5. **`/model` in an empty session.** [model-picker-empty-120x40](../../../fixtures/selection/model-picker-empty-120x40.json), evidence `b385672f-451e-4b8a-8dec-211c9d3b404d`.
   - Invocation: `/model` with Enter before any prompt. Then Up, Down, Down, Down, Up, Up and Esc. Then `/model` again, Down ×3 and Enter.
   - Observed: a "Select model" picker with five built-in entries:
     - Default (recommended), checked `✔` and focused;
     - Opus;
     - Fable;
     - Sonnet;
     - Haiku.
   - Observed: each entry shows a label, a description and a price. The picker also has an effort row and the footer `↑/↓ to navigate · s to use this session only · Enter to save · Esc to cancel`. Up and Down wrap.
   - Observed: Esc adds `⎿  Kept model as Opus 5.5 (default)` and writes no setting.
   - Observed: Enter on Sonnet applies it at once, with no confirmation. It adds `⎿  Set model to Sonnet 5.5 and saved as your default for new sessions`, writes `"model": "sonnet"` (the alias) to user `settings.json` and changes the header label.
   - Observed: no request is made.
   - Negative path: Esc, and moving the focus without Enter, write nothing.
6. **`/model` in a populated session.** [model-picker-populated-120x40](../../../fixtures/selection/model-picker-populated-120x40.json), evidence `d78c4f44-1573-4b10-8db9-bb99d01f587f`.
   - Invocation: one prompt answered by the mock, then `/model` with Esc. Then `/model`, Sonnet, Enter, and in the confirmation Down, Up and Esc. Then Sonnet again, Enter and Enter. Then a second prompt.
   - Observed: the picker is identical, row for row, to entry 5.
   - Observed: choosing a different model first shows "Switch model?" ("Your next response will be slower and use more tokens"; "This conversation is cached for the current model…"). It offers "Yes, switch to Sonnet 5.5" (focused) and "No, go back".
   - Observed: Esc in the confirmation returns to the picker, with the focus back on the current model, and writes nothing. Confirming gives the same result line and settings write as entry 5.
   - Observed: requests, in order:
     - `claude-haiku-5-5` (session naming, no tools) and `claude-opus-5-5` (the turn) for prompt 1;
     - `claude-haiku-5-5` and `claude-sonnet-5-5` for prompt 2.
   - Observed: the `claude-sonnet-5-5` request carries the whole history, including both `/model` command records (the cancelled "Kept model as" one too). A system message names the new model.
   - Static reading, not measured: the confirmation appears only while the cache is warm (less than the TTL since the last reply, request or cache renewal), when output tokens are above 0 and no switch was confirmed at the current count, and when the target is a different model from the current one and from the last reply's. The TTL here is 300000 ms: the main-thread requests carried `cache_control` without a `ttl`, the 5-minute default. The bundle uses 3600000 ms when the one-hour TTL applies to the REPL main thread. This entry measured `/model` about 3 s after the reply; entry 11 measures it after more than 330 s.
   - Negative path: Esc in the confirmation, then Esc in the picker. No setting is written, and no request is made until a prompt is submitted.
7. **`-p --model <full ID>`.** [print-model-full-id](../../../fixtures/selection/print-model-full-id.json), evidence `5780e890-c19f-45c3-9e7d-59b89f2e4936`.
   - Invocation: `-p --model claude-sonnet-4-6 "Reply with one line."`, and the same with `anthropic::claude-sonnet-4-6`.
   - Observed: `Mock reply.` and LF on stdout, empty stderr, exit 0. Exactly one request, the main turn, with the ID unchanged; print mode makes no helper request.
   - Observed: the request parameters follow the comparator's catalog entry. For this ID: `max_tokens` 32000, effort `high`, and an `anthropic-beta` list without `per-turn-control` and `mid-conversation-tool-changes`. The default model gets 128000, `medium` and both betas.
   - Observed: `anthropic::claude-sonnet-4-6` is sent whole, as the model string, with no warning.
   - Observed: no setting is written. The temporary directory gets `claude/`. The file-watch probe directory under it is timed and is not compared: the bundle removes it once the probe settles, so a process that exits first leaves it. Every run of entries 7 and 8 (0.47 to 0.56 s) left it.
   - Negative path: entry 8 (unknown ID); `--model` without a value is in `fixtures/cli/missing-model-value.json`.
8. **`-p --model <alias>` and `<unknown ID>`.** [print-model-alias-and-unknown](../../../fixtures/selection/print-model-alias-and-unknown.json), evidence `57e29576-c1f7-425c-9407-66ed6c0a918f`.
   - Invocation: `-p --model <value> "Reply with one line."` for each of the comparator's nine aliases, and for `no-such-model-c04` with the mock accepting it, refusing it once with 404, and refusing it every time.
   - Observed, aliases: one request each, to these models:
     - `sonnet`, `sonnet[1m]` and `opusplan` to `claude-sonnet-5-5`;
     - `opus`, `opus[1m]` and `best` to `claude-opus-5-5`;
     - `haiku` to `claude-haiku-5-5`;
     - `fable` and `fable[1m]` to `claude-fable-5-2`.
   - Observed: all aliases get `max_tokens` 128000 and effort `medium`. The `[1m]` requests are identical to the plain alias, and the suffix is not sent. Haiku sends the same betas in another order.
   - Observed: a system-role message in the request names the resolved label and ID, not the alias. `Mock reply.`, exit 0, and nothing is written to settings.
   - Observed, unknown ID: it is sent unchanged, with no check against a list, and the system-role message names only the ID. Stderr gets `Claude Code doesn't recognize the model "no-such-model-c04", so it assumes a context window of 1m tokens. …` and a `[claude-code:unrecognized_model]` line.
   - Observed: with the mock accepting the ID, the result is `Mock reply.` and exit 0.
   - Observed: after a single 404, one non-streaming request goes to the same destination, and its reply is printed. Exit 0.
   - Negative path: with a persistent 404, the streamed request and the non-streaming fallback both fail. Stdout gets `There's an issue with the selected model (no-such-model-c04). It may not exist or you may not have access to it. Run --model to pick a different model.`. Exit 1 after about 0.5 s, with no further retry.

Measured in wave 3:

11. **`/model` after the cache has gone cold.** [model-picker-cold-cache-120x40](../../../fixtures/selection/model-picker-cold-cache-120x40.json), evidence `082dfa90-0a76-4449-8d9b-5dabbfafa977`.
    - Invocation, case "cold": one prompt answered by the mock, 330000 ms without input, then `/model`, Down ×3 and Enter, about 338.6 s after the reply. Then a second prompt.
    - Invocation, case "warm then cold": the same choice about 8 s after the reply shows "Switch model?", which is cancelled with Esc and Esc. After 315000 ms more, the same choice is made again, about 334.5 s after the reply.
    - Preconditions: the main-thread request of prompt 1 carried `cache_control` `{"type": "ephemeral"}` without a `ttl`, so the TTL in effect is 300000 ms. No request reached the mock during the idle period.
    - Observed: the picker is the one of entries 5 and 6. Enter on Sonnet applies it at once, with no confirmation, and adds `⎿  Set model to Sonnet 5.5 and saved as your default for new sessions`.
    - Observed: `"model": "sonnet"` is written to user `settings.json`, which is rewritten with LF line endings. The header changes to Sonnet 5.5.
    - Observed: a cancelled warm confirmation does not change the cold result; its `Kept model as Opus 5.5 (default)` line stays in the transcript.
    - Observed: the next prompt sends `claude-haiku-5-5` (session naming) and then `claude-sonnet-5-5` with the whole history. That history includes the `/model` records (the cancelled one too, in the second case) and a final system-role message naming the new model. Requests: haiku, opus, haiku, sonnet.
    - Negative path: the warm case of entry 6, where the confirmation appears and Esc keeps the model.
    - Unmeasured: the boundary at 300000 ms itself, the one-hour TTL and a PreModelSwitch hook.
12. **`s` (this session only) in the picker.** [model-picker-session-only-120x40](../../../fixtures/selection/model-picker-session-only-120x40.json), evidence `9858189d-eb93-4818-a7f3-99b03b2be7ce`.
    - Invocation: `/model` in an empty session, Down ×3 to Sonnet, then `s`. Then `/model` again and Esc. Then one prompt.
    - Observed: the picker closes on the key itself and adds `⎿  Set model to Sonnet 5.5 for this session only`. The header changes to Sonnet 5.5, and the footer names no model.
    - Observed: `settings.json` is not written (bytes unchanged), and `.claude.json` gains no model key.
    - Observed: the reopened picker shows `❯ 4. Sonnet ✔` checked and focused, with Default unchecked. No "for this session only (base model: …)" line appears. Esc adds `⎿  Kept model as Sonnet 5.5`.
    - Observed: the next prompt sends `claude-haiku-5-5` and then `claude-sonnet-5-5` (effort `medium`, `max_tokens` 128000). The user message carries both `/model` records, ``Set model to `Sonnet 5.5` for this session only`` and ``Kept model as `Sonnet 5.5` ``.
    - Observed: the resume hint after exit is `claude --resume <id>`, without the session model.
    - Negative path: Enter instead of `s` saves the alias (entry 5); Esc writes nothing.
    - Static reading: the "base model" line needs a separate per-session model that resolves differently from the main one. `s` did not set one, and what sets it was not identified. A relaunch after `s` was not measured.
13. **Effort keys in the picker.** [model-picker-effort-120x40](../../../fixtures/selection/model-picker-effort-120x40.json), evidence `724fb162-03ae-4292-8fa0-0d299f6eeaab`; the timed notice after the save, `b5f5084e-0f5f-4d83-8961-26b3af2287d3`.
    - Invocation: `/model` in an empty session with Default focused; Right ×5, Left ×6 and Esc. Then `/model`, Right and Enter. Then one prompt.
    - Observed: the effort row steps through `○ Low effort`, `◐ Medium effort (default)`, `● High effort`, `◉ xHigh effort` and `◈ Max effort`, each followed by `←/→ to adjust`. Right clamps at Max and Left at Low; there is no wrap.
    - Observed: Max adds the line `May use excessive tokens resulting in long response times or overthinking. Use sparingly for the hardest tasks.` and the panel moves up one row until it closes.
    - Observed: Esc adds `⎿  Kept model as Opus 5.5 (default)`. The effort is discarded, nothing is written, and the next opening shows Medium (default) again.
    - Observed: Enter with High adds `⎿  Set model to Opus 5.5 (default) and saved as your default for new sessions with high effort`. The header becomes `Opus 5.5 with high effort · API Usage Billing` and keeps that suffix.
    - Observed, timed: the save also posts a new effort notice. Row 35 shows `● high · /effort` for about 10 s after the Enter, then stays blank. A prompt sent before then neither ends nor renews the notice. In four runs it was last shown 9.63 to 9.70 s after the Enter key and was gone by 10.15 to 10.21 s, both with no input and with the fixture's prompt at 3.8 s. The bundle posts this notice with a 10000 ms timeout (static reading). The first runs' last snapshot came only about 8.2 s after the save, so they had not shown its end.
    - Observed: user settings become `{"modelSettings": {"claude-opus-5-5": {"effortLevel": "high"}}, "theme": "auto"}`. The effort is keyed by the resolved ID, and no model key is written.
    - Observed: the save step also writes `.claude.json` itself (tip-history entries) in every run. C03's boot write at about 10 s after the composer's first frame is separate. In these runs it came 6.6 to 7.6 s before the save, whose Enter came 16.8 to 17.4 s after the first frame. When the save Enter came 9.2 to 9.6 s after the first frame, the boot write fell in the save step or up to 2.5 s after the Enter (independent verification runs, evidence `2c95ffbb-3633-4d02-998a-e281e3e9a9d6`). The fixture leaves it out of file lists.
    - Restated in wave 4: those times count from the composer's first frame, the frame the boot-write rule uses (evidence `9f0046b3-c1e5-4051-8417-56bbd5798a77`, re-read from the existing captures). The earlier text counted "about 15.5 s" and "about 8 s" from the driver's settled composer step, which ended 1.2 to 1.8 s after that frame. The fixture's `timedEffects.timeReference` lists each run.
    - Observed: the turn request to `claude-opus-5-5` carries `output_config.effort` `"high"`; every other top-level field is the same as at the default effort, including `max_tokens` 128000 and adaptive thinking. The session-naming request stays at `"medium"`. The history record puts the effort in backticks (``with `high` effort``).
    - Negative path: Esc after moving the effort; Right at Max and Left at Low change nothing.
    - Effort keys on a non-default entry, `s` with a changed effort, `/effort`, and a relaunch after saving were measured in wave 4 (entries 17 to 20).
14. **Interactive `--model`.** [launch-model-flag-120x40](../../../fixtures/selection/launch-model-flag-120x40.json), evidence `f4e0d346-6809-49f6-a4a3-de69debb4a69`.
    - Invocation: an interactive launch with `--model claude-sonnet-4-6` or `--model sonnet`. Then Ctrl+O twice, `/status` and Esc, `/model` and Esc, one prompt, and Ctrl+C twice.
    - Observed: the header shows the resolved label (`Sonnet 4.6` or `Sonnet 5.5`), and the footer shows no model.
    - Observed: neither launch shows an origin. There is no "1 more notice hidden" row and no `Using …` line under Ctrl+O.
    - Observed: `/status` shows `Model: claude-sonnet-4-6`, or `sonnet (claude-sonnet-5-5)` for the alias, with `Setting sources: User settings`. The remote rows read `not fetched — not available with a custom ANTHROPIC_BASE_URL`.
    - Observed: for the full ID, the picker adds `❯ 6. Sonnet 4.6 ✔  Newer version available · select Sonnet for Sonnet 5.5` with `● High effort (default)`. For the alias, it checks and focuses `4. Sonnet`.
    - Observed: Esc adds `Kept model as Sonnet 4.6` or `Kept model as Sonnet 5.5`.
    - Observed, turn request: `claude-sonnet-4-6` with effort `high` and `max_tokens` 32000, or `claude-sonnet-5-5` with effort `medium` and 128000. Nothing is saved.
    - Observed: the resume hint after exit repeats the launch value: `claude --model claude-sonnet-4-6 --resume <id>` or `claude --model sonnet --resume <id>`.
    - Negative path: Esc in the picker keeps the launched model and writes nothing. Unknown IDs and a missing value are covered in print mode (entries 7 and 8) and were not measured interactively.
15. **`ANTHROPIC_MODEL` in an interactive launch.** [env-model-120x40](../../../fixtures/selection/env-model-120x40.json), evidence `df24dfe1-abb2-43dd-90ec-a7bc750fc4a0`.
    - Invocation: the steps of entry 14 without `--model`, and with `ANTHROPIC_MODEL=claude-sonnet-4-6` in three cases:
      - alone;
      - with user settings `"model": "claude-opus-4-6"`;
      - with project settings `"model": "claude-opus-4-6"`.
    - A control case has the project settings without the variable.
    - Observed: all three cases match the full-ID case of entry 14 step for step. The variable wins over both settings files; the turn request goes to `claude-sonnet-4-6` (effort `high`, `max_tokens` 32000); and no origin is shown.
    - Observed, the only differences from entry 14: in the project case, `/status` lists `Setting sources: User settings, Shared project settings`; and the resume hint is `claude --resume <id>`, without `--model`.
    - Observed, control: the header shows `Opus 4.6`, row 9 `1 more notice hidden (ctrl+o to expand)`, and Ctrl+O `Using Opus 4.6 (from .claude\settings.json) · /model`. The request goes to `claude-opus-4-6` (effort `high`, `max_tokens` 64000).
    - Observed: no settings file is written in any case.
    - Negative path: the control.
    - Unmeasured interactively: `ANTHROPIC_MODEL` with an alias, an unknown ID, together with `--model`, or against local or managed settings.

Measured in wave 4:

16. **Session-naming model by key form.** [session-naming-key-form-120x40](../../../fixtures/selection/session-naming-key-form-120x40.json), evidence `c3f62b8b-0506-4dbe-af53-049ee164aba1`; print control `200bc685-57b2-4436-95ad-1cba6ef1e8b8`.
    - Invocation: an interactive launch with one prompt and Ctrl+C twice, with a dummy key of three forms: `sk-ant-api03-…`, `sk-ant-dummy-…` and `sk-dummy-…`. Print control: `-p --model haiku "Reply with one line."` with all three forms, and `-p "Reply with one line."` with the first two.
    - Preconditions: no `ANTHROPIC_SMALL_FAST_MODEL`, `ANTHROPIC_DEFAULT_HAIKU_MODEL`, `ANTHROPIC_AUTH_TOKEN` or settings model.
    - Observed: with `sk-ant-api03-…`, the session-naming request (0 tools, the title schema, effort `medium`) goes to `claude-haiku-5-5`. With the other two forms it goes to `claude-opus-5-5`, the main model, and its `anthropic-beta` list gains a leading `claude-code-20250219`; every other compared field is the same.
    - Observed: the turn request, every screen and every file change are the same for all three forms.
    - Observed, print: `--model haiku` sends one request to `claude-haiku-5-5`, and the default sends one to `claude-opus-5-5`, with every form. Print mode makes no helper request.
    - Classification: the drivers of entries 6, 8 and 11 to 15, and the verification runs `2c95ffbb`, all used an `sk-ant-api03-` key. In those fixtures every `claude-haiku-5-5` session-naming request is a helper request and depends on the key form. The `haiku` alias request of entry 8 is a selected model and does not, and the `5. Haiku` picker rows are catalog entries. Each of the seven fixtures now has a `keyForm` field saying which is which.
    - Static reading: the bundle sends helper requests to the small model when the key starts with `sk-ant-` with `api` at characters 7 to 9 and `ANTHROPIC_AUTH_TOKEN` is unset; otherwise to the main model, unless a variable, gateway, provider or account check selects the small one. Those checks were not measured.
    - Negative path: the `sk-ant-api03-` form, as in every earlier fixture.
17. **Effort keys on a non-default entry.** [model-picker-effort-nondefault-120x40](../../../fixtures/selection/model-picker-effort-nondefault-120x40.json), evidence `7a76ee6a-61e9-414c-a63c-a6eaaf885ce5`.
    - Invocation: `/model` in an empty session. Down ×4 to Haiku, Right; Up to Sonnet, Right; Up ×3, Down ×4 and Up back to Sonnet; Right (Max), Down, Up, Left; Enter. Then `/model` and Esc, one prompt and Ctrl+C twice.
    - Observed: before any arrow key, every entry shows `◐ Medium effort (default)`.
    - Observed: Right on Haiku gives `● High effort`. A changed level stays while the focus moves: Sonnet shows High, and after Right there `◉ xHigh effort` stays on every entry, Default included. Max on Sonnet adds the warning line and moves the panel up one row; Max and the warning stay when the focus moves to Haiku. Left gives xHigh, and the panel stays up.
    - Observed: Enter on Sonnet with xHigh adds `⎿  Set model to Sonnet 5.5 and saved as your default for new sessions with xhigh effort`. The header becomes `Sonnet 5.5 with xhigh effort · API Usage Billing`, and a new notice `◉ xhigh · /effort` is posted.
    - Observed: user settings become `{"modelSettings": {"claude-sonnet-5-5": {"effortLevel": "xhigh"}}, "theme": "auto", "model": "sonnet"}`, with LF line endings: one Enter saves the alias and the effort under the resolved ID.
    - Observed: the reopened picker shows `❯ 4. Sonnet ✔` with `◉ xHigh effort` and no "(default)". Esc adds `⎿  Kept model as Sonnet 5.5`.
    - Observed: the turn goes to `claude-sonnet-5-5` with effort `xhigh` and `max_tokens` 128000. The history has the save record after a caveat, then the `Kept model as` record without one.
    - Negative path: Esc in the reopened picker writes nothing.
    - Unmeasured: a save with Max or xHigh on an entry that does not support it. The bundle shows High there, but all five entries offered every level.
18. **`s` after the effort was changed.** [model-picker-session-only-effort-120x40](../../../fixtures/selection/model-picker-session-only-effort-120x40.json), evidence `fe86b1fd-80b9-41d6-a477-9bdf518b4fe3`.
    - Invocation: `/model`, Right (High) on Default, `s`. Then `/model`, Down ×3 to Sonnet, Right (xHigh), `s`. Then `/model` and Esc, one prompt and Ctrl+C twice.
    - Observed: the first `s` adds `⎿  Set model to Opus 5.5 (default) for this session only with high effort`. The header becomes `Opus 5.5 with high effort`, and a new notice `● high · /effort` is posted.
    - Observed: the reopened picker keeps Default checked and shows `● High effort`, without "(default)", on every entry the focus reaches.
    - Observed: the second `s` adds `⎿  Set model to Sonnet 5.5 for this session only with xhigh effort`. The header becomes `Sonnet 5.5 with xhigh effort`, and the notice `◉ xhigh · /effort`.
    - Observed: the third opening checks and focuses Sonnet with `◉ xHigh effort`. Esc adds `⎿  Kept model as Sonnet 5.5`.
    - Observed: `settings.json` keeps its seeded bytes and CRLF throughout, and `.claude.json` has no model or effort key.
    - Observed: the turn goes to `claude-sonnet-5-5` with effort `xhigh`. The history has both session-only records, each after a caveat, then the `Kept model as` record without one. The resume hint is `claude --resume <id>`.
    - Negative path: Enter saves instead (entry 17); Esc writes nothing.
    - Unmeasured: a relaunch after `s`.
19. **`/effort`.** [effort-command-120x40](../../../fixtures/selection/effort-command-120x40.json), evidence `e9325cf3-6717-42a5-8ebe-851cb6f939f2`.
    - Invocation, case "panel and arguments": `/effort`; Right ×4, Left ×5 and Esc. `/effort`, Right and Enter; one prompt. `/effort`, Left ×2 and `s`. Then `/effort low`, `/effort auto` and `/effort bogus`. `/effort` and Esc; a second prompt.
    - Invocation, case "max, Tab and the argument max": `/effort`, Right ×3 and Enter. `/effort`, Tab, Tab and Esc. `/effort max`; one prompt.
    - Observed: `/effort` replaces the composer with an Effort panel. It shows "Faster … Smarter", a slider over `low medium high xhigh max` with `▲` at the level in effect, `Ultracode  off` with `Tab to toggle`, and the footer `←/→ to adjust · s to use this session only · Enter to save · Esc to cancel`.
    - Observed: Right and Left move the marker and clamp at both ends. At Max the panel adds the warning line and moves up one row, and the footer becomes `←/→ to adjust · Enter to use this session only · Esc to cancel`. Left moves the panel back down.
    - Observed: Tab at Max shows `Ultracode  on` and `Ultracode: dynamic workflows on every task`; a second Tab turns it off.
    - Observed: Esc adds `⎿  Cancelled` and writes nothing.
    - Observed: Enter at High adds `⎿  Set effort level to high (saved as your default for new sessions): Comprehensive implementation with extensive testing and documentation`, wrapped. The header becomes `Opus 5.5 with high effort`, and the notice `● high · /effort`. User settings gain `"modelSettings": {"claude-opus-5-5": {"effortLevel": "high"}}` after `theme`. The next turn has effort `high`.
    - Observed: the panel reopens at High. `s` at Low adds `⎿  Set effort level to low (this session only): Quick, straightforward implementation with minimal overhead`. The header becomes `with low effort` and the notice `○ low · /effort`; settings are not written.
    - Observed: `/effort low` saves Low with the "saved as your default" line and rewrites settings with `modelSettings` first.
    - Observed: `/effort auto` adds `⎿  Effort level set to auto` and leaves `"claude-opus-5-5": {}` in settings. The header suffix goes, a new notice `◐ medium · /effort` is posted, and the next turn has effort `medium`.
    - Observed: `/effort bogus` adds `⎿  Unknown option: bogus. Options: low, medium, high, xhigh, max, auto, ultracode [on|off]` and changes nothing.
    - Observed: Enter at Max and `/effort max` both apply Max to this session only (`Set effort level to max (this session only): Maximum capability with deepest reasoning. …`). The header becomes `with max effort` and the notice `◈ max · /effort`; settings are not written. The turn has effort `max`.
    - Observed: every `/effort` record is sent as history after a local-command caveat, `Cancelled` included, with the argument in `<command-args>`.
    - Negative path: Esc; `/effort bogus`.
    - Unmeasured: `/effort medium`, `high`, `xhigh` and `ultracode on|off`; Tab below Max; Enter with Ultracode on; `s` at Max.
20. **Relaunch after saving a model and an effort.** [relaunch-after-model-effort-save-120x40](../../../fixtures/selection/relaunch-after-model-effort-save-120x40.json), evidence `0da9f51c-5687-4a1f-8d67-3f01ca65c1a4`.
    - Invocation: launch 1: `/model`, Down ×3 to Sonnet, Right (High), Enter and Ctrl+C twice. Launch 2, with the same profile, key and mock: `/model` and Esc, one prompt and Ctrl+C twice.
    - Observed, launch 1: `⎿  Set model to Sonnet 5.5 and saved as your default for new sessions with high effort`. User settings become `{"modelSettings": {"claude-sonnet-5-5": {"effortLevel": "high"}}, "theme": "auto", "model": "sonnet"}`. No request is made.
    - Observed, launch 2: from the composer's first frame, the header reads `Sonnet 5.5 with high effort · API Usage Billing` and row 35 shows the start-up notice `● high · /effort`. The Auto mode banner is not shown again.
    - Observed: the picker checks and focuses Sonnet with `● High effort`, without "(default)". Esc adds `⎿  Kept model as Sonnet 5.5`.
    - Observed: the turn goes to `claude-sonnet-5-5` with effort `high`, after a session-naming request. The history holds only the `Kept model as` record, without a caveat.
    - Observed: launch 2 leaves `settings.json` byte for byte and adds no model or effort key to `.claude.json` and no backup. It adds only its transcript and `memory/`.
    - Negative path: Esc in launch 2 writes nothing.
    - Unmeasured: a relaunch after `s`, and a saved effort for a model that is not in effect.
21. **A save while the start-up notice is shown.** [model-picker-save-during-startup-notice-120x40](../../../fixtures/selection/model-picker-save-during-startup-notice-120x40.json), evidence `a0d7cb95-16b1-4243-ac95-f162c9e8a72b`.
    - Invocation: without waiting for the screen to settle, `/model` 0.3 s after the composer's first frame, Enter, Right (High), then Enter (case "save") or Esc (case "close") 1.35 to 1.37 s after the first frame. Then a snapshot about every 0.26 s for 19 s, and exit.
    - Preconditions: times count from the composer's first frame, which arrived 0.40 to 0.89 s after start and carries the start-up notice `◐ medium · /effort`.
    - Observed, save: from the first snapshot after the Enter (1.70 s), the result line, the header suffix `with high effort` and a new notice `● high · /effort`. The notice was last seen 10.05 to 10.06 s after the save Enter and was gone by 10.31 to 10.32 s; the start-up notice's window plays no part. Settings as in entry 13.
    - Observed, close: `⎿  Kept model as Opus 5.5 (default)`, and row 35 is blank from the first snapshot (1.69 to 1.71 s) to the end. The start-up notice does not return.
    - Observed: in both cases the footer suffix ` · ← for agents` was last seen at 9.84 to 9.89 s and gone by 10.10 to 10.15 s, and the boot write fell between 9.84 and 10.15 s. Neither the save nor Esc moves them.
    - Observed, across entries 17 to 21: closing the picker or the `/effort` panel without changing the level leaves row 35 blank even 5 to 9 s into a notice's window. A slash menu that covers row 35 while a command is typed does not end the notice.
    - Negative path: case "close".
    - Unmeasured: why closing ends the notice. The bundle re-posts the notice when the displayed level changes; the rest is a partial static reading.

Measured in wave 7:

23. **Relaunch after `s`.** [relaunch-after-session-only-120x40](../../../fixtures/selection/relaunch-after-session-only-120x40.json), evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`.
    - Invocation: launch 1: `/model`, Down ×3 to Sonnet, then `s` (case "model only") or Right (High) and `s` (case "model and effort"); Ctrl+C twice. Launch 2, with the same profile, key and mock: `/model` and Esc, one prompt and Ctrl+C twice.
    - Observed, launch 1: `⎿  Set model to Sonnet 5.5 for this session only`, or `… for this session only with high effort` with the header `Sonnet 5.5 with high effort` and the notice `● high · /effort`. No request.
    - Observed, launch 2, both cases: the header reads `Opus 5.5 · API Usage Billing` and the start-up notice `◐ medium · /effort`. The picker checks and focuses Default with `◐ Medium effort (default)`; Esc adds `⎿  Kept model as Opus 5.5 (default)`. The turn goes to `claude-opus-5-5` with effort `medium`.
    - Observed: neither launch writes `settings.json` (it keeps its seeded bytes and CRLF) or a model or effort key to `.claude.json`.
    - Negative path: Enter instead of `s` (entry 20).
24. **`/effort` levels, Ultracode and the remaining panel keys.** [effort-levels-and-ultracode-120x40](../../../fixtures/selection/effort-levels-and-ultracode-120x40.json), evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`.
    - Invocation, case "arguments": `/effort medium`, `/effort high`, `/effort xhigh`, a prompt, `/effort ultracode on`, a prompt, `/effort ultracode off`, a prompt.
    - Invocation, case "panel keys": `/effort`, Tab, Tab, Esc; `/effort`, Right ×3, `s`; `/effort`, Right ×3, Tab, Enter; a prompt; `/effort`, Esc.
    - Observed: each argument saves the level for the model in effect with `(saved as your default for new sessions)` and its description, and the header names it, even `with medium effort`, the model's default. The first write appends `modelSettings` after `theme`; later writes put it first. The next turn has effort `xhigh`.
    - Observed: `/effort ultracode on` adds `⎿  Ultracode on (this session only): dynamic workflows on every task. Effort stays xhigh.` The logo gains `▄╱✦`, the notice becomes `◉ xhigh · ultracode · /effort` and the composer rule carries ` ultracode `. `off` adds `⎿  Ultracode off. Effort stays xhigh.` and restores them. Neither writes settings.
    - Observed: with Ultracode on, each turn's user message carries an attached `workflow-authoring` reference and the following system-role text begins `Ultracode is on: optimize for the most exhaustive, correct answer …`; after `off` it reads `Ultracode is off — the Workflow tool's standard opt-in rule applies again.` Model, effort, `max_tokens`, beta list and tool names are unchanged.
    - Observed: Tab below Max shows `Ultracode  on` and its line, and the footer becomes `←/→ to adjust · Enter to use this session only · Esc to cancel`; a second Tab restores it. `s` at Max applies `max (this session only)`, although the Max footer does not list `s`. Tab and Enter at Max add `Ultracode on (this session only): … Effort stays max.`, and the turn has effort `max`. Esc in a later panel keeps Ultracode on.
    - Negative path: Esc (`Cancelled`) writes nothing; Right at Max changes nothing.
    - Unmeasured: `/effort ultracode` with dynamic workflows turned off in `/config` (static reading only).
25. **A save at an unsupported level.** [effort-save-unsupported-level-120x40](../../../fixtures/selection/effort-save-unsupported-level-120x40.json), evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`.
    - Invocation: `--model claude-sonnet-4-6`. Case "picker": `/model`, Up ×2 to Sonnet, Right ×2 (xHigh), Down ×2 back to the `6. Sonnet 4.6` entry, Enter; `/model` and Esc; a prompt. Case "command": `/effort xhigh`; `/effort` and Esc; a prompt.
    - Preconditions: by static reading, `claude-sonnet-4-6` supports low, medium, high and max, with default high.
    - Observed: the picker lists the `--model` ID as `6. Sonnet 4.6 ✔  Newer version available · select Sonnet for Sonnet 5.5` with `● High effort (default)`. Moving back to it from xHigh shows `● High effort (default)`.
    - Observed: Enter adds `⎿  Set model to Sonnet 4.6 and saved as your default for new sessions with xhigh effort`, and `/effort xhigh` adds `Set effort level to xhigh (saved as your default for new sessions): …`. Both write `"effortLevel": "xhigh"` under `modelSettings.claude-sonnet-4-6`; the picker also saves `"model": "claude-sonnet-4-6"`, the full ID.
    - Observed: the header says `Sonnet 4.6 with high effort`, the reopened picker shows `● High effort (default)`, and the turn is sent with effort `high` and `max_tokens` 32000. The `/effort` panel puts its marker at xhigh and has no Ultracode column.
    - Negative path: the same keys on a model that supports the level (entries 17 and 24).
    - Unmeasured: Max on this model, and a relaunch with the saved xhigh.
26. **`--model` and `ANTHROPIC_MODEL` with unknown, provider-qualified and alias values.** [launch-model-unknown-qualified-alias-120x40](../../../fixtures/selection/launch-model-unknown-qualified-alias-120x40.json), evidence `333b4f01-4c0e-4acd-9c24-b9bbba3275be`.
    - Invocation: six interactive launches: `--model no-such-model-c04`, `--model anthropic::claude-sonnet-4-6`, `ANTHROPIC_MODEL` with each of those, `ANTHROPIC_MODEL=sonnet`, and `ANTHROPIC_MODEL=claude-sonnet-4-6` with `--model sonnet`. Each: Ctrl+O twice, `/status` and Esc, `/model` and Esc, one prompt and Ctrl+C twice.
    - Preconditions: no settings model. The mock answers any model ID.
    - Observed, unknown ID: the header shows the ID, a row reads `⚠ Model "no-such-model-c04" isn't recognized · context assumed to be 1m tokens · update Claude Code, or see the docs`, and the notice is `● high · /effort`. The picker adds `6. no-such-model-c04 ✔  Custom model` with `● High effort (default)`. The turn is sent to that ID with effort `high` and `max_tokens` 32000.
    - Observed, `anthropic::claude-sonnet-4-6`: no warning. The header and picker show `Sonnet 4.6` (`6. Sonnet 4.6 ✔  Newer version available · select Sonnet for Sonnet 5.5`), `/status` shows `Model: anthropic::claude-sonnet-4-6`, and the turn is sent with the whole string as its model and the beta list of `claude-sonnet-4-6`.
    - Observed, alias: `ANTHROPIC_MODEL=sonnet` gives `Sonnet 5.5`, `/status` `Model: sonnet (claude-sonnet-5-5)`, the Sonnet entry checked, effort `medium` and `claude-sonnet-5-5`. With `--model sonnet` as well, `--model` wins over `ANTHROPIC_MODEL=claude-sonnet-4-6`, and every screen and request equals the alias case.
    - Observed: the flag and the variable give the same screens and requests; only the resume hint differs (`claude --model <value> --resume <id>` for the flag). No screen names either origin, and nothing is written to `settings.json`.
    - Negative path: an unknown ID is not refused at start; an interactive 404 was not measured.
    - Unmeasured: either value against local or managed settings.
28. **Session-naming model under `ANTHROPIC_SMALL_FAST_MODEL`, `ANTHROPIC_DEFAULT_HAIKU_MODEL` and `ANTHROPIC_AUTH_TOKEN`.** [session-naming-helper-variables-120x40](../../../fixtures/selection/session-naming-helper-variables-120x40.json), evidence `d7176ede-1d6a-4da0-a72b-40143f15fb88`.
    - Invocation: interactive, one prompt and Ctrl+C twice; print, `-p` with the prompt as an argument (stdin at EOF) or on stdin. Each case sets one variable, with a dummy key of each form of entry 16; one case sets a dummy token and no key.
    - Observed, interactive: with `ANTHROPIC_SMALL_FAST_MODEL`, the session-naming request goes to that ID for every key form; with `ANTHROPIC_DEFAULT_HAIKU_MODEL`, to that ID for every key form. Both are sent with effort `high` and `max_tokens` 32000; only the first has `claude-code-20250219` in its beta list.
    - Observed, interactive: with `ANTHROPIC_AUTH_TOKEN`, it goes to the main model `claude-opus-5-5` for every key form, `sk-ant-api03-` included. Requests carry `Authorization: Bearer` with the token, and `x-api-key` when a key is set. With both set, the start screen warns `⚠ Both ANTHROPIC_AUTH_TOKEN and ANTHROPIC_API_KEY set · auth may not work as expected` with two hint lines.
    - Observed: the turn is unchanged in every case (`claude-opus-5-5`, effort `medium`).
    - Observed, print: every case makes one request, to `claude-opus-5-5` with 14 tools, and no session-naming request. Stdout is `Mock reply.`, stderr is empty and nothing warns about two credentials. No output contains any part of the key or the token.
    - Negative path: without these variables the key form decides (entry 16).
    - Unmeasured: a gateway, another provider and an account.

### Multi-provider differences (ADR 0001)

- **Provider list.** Status reports one provider and one credential source, and `/login` offers the comparator's own account types and clouds. Ryuzi reports and adds access per Provider (`/login [provider]`).
- **Built-in models.** The `/model` entries, labels, prices and alias resolution come from a built-in catalog, and so do the request parameters per model. ADR 0001 forbids a built-in list: Ryuzi offers Provider-catalog or configured IDs and sends the chosen ID unchanged.
- **Saved value.** The comparator saves the alias (`"model": "sonnet"`), not an ID. The alias wording is open under D1.
- **Provider-qualified IDs.** The comparator does not parse `provider::model`: interactively it shows `anthropic::claude-sonnet-4-6` as `Sonnet 4.6`, applies that catalog entry's parameters and sends the whole string (entry 26). Ryuzi routes it to the named Provider and sends only the model part.
- **Consent.** The populated-session confirmation is about cache and cost and appears within one Provider. ADR 0001 requires informed consent before history goes to a different Provider. The comparator also sends `/model` and `/login` command records as conversation history, and a session-naming request with each prompt to a small model (compare D5 and the glossary's "choosing a Model is not a turn").
- **Cold cache.** More than the TTL after the last reply, the comparator applies a different model at once and still sends the whole history to it (entry 11). Under ADR 0001, consent before history goes to a different Provider does not depend on cache state.
- **Logout scope.** The comparator logs out of its one account, with one message (entry 9). Interactive `/logout` also clears the key approvals and resets the onboarding (entry 27); `auth logout` keeps both, and neither removes an environment token, key or `apiKeyHelper` setting (entry 29). Ryuzi manages access per Provider; the ADRs do not yet say what logout removes or prints per Provider.
- **Key consent.** The comparator asks once per environment key and remembers the answer as the key's last 20 characters in its profile; a key declined at the first run blocks the onboarding behind its own account login (entry 22). [ADR 0010](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md) (D8) keeps the prompt but stores no part of the key, and [ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md) (D19) drops the start-up reachability check that the first run and the launch after `/logout` depend on.
- **Remote settings and policy.** With a key, the comparator fetches `/api/claude_code/settings` and `/api/claude_code/policy_limits` from `api.anthropic.com`, sending the key. It does so with nonessential traffic off, and even for `auth status` and `auth logout` (entry 10). Settled as a deliberate difference by [ADR 0016](../../../docs/adr/0016-no-remote-managed-settings-or-policy-requests.md) (D14): Ryuzi never requests remote managed settings or policy limits.
- **Per-model parameters and effort.** Effort levels, their default, `max_tokens` and the system-message placement come from the built-in catalog, and the saved effort is keyed by the comparator's model ID (entries 13 to 15, 17 to 21 and 24). An unsupported level is saved and reported but the default is sent (entry 25), and an unknown ID gets fallback parameters (entry 26). Ryuzi has no built-in catalog.
- **Ultracode.** A session-only mode of the comparator's catalog and tools; with it on, each turn carries an attached workflow reference and a system-role instruction (entry 24). Ryuzi has no such mode, and under [ADR 0013](../../../docs/adr/0013-command-records-are-not-turns.md) sends no command records.
- **Helper model.** The comparator sends its session-naming request to the ID in `ANTHROPIC_SMALL_FAST_MODEL` or `ANTHROPIC_DEFAULT_HAIKU_MODEL` if set; otherwise to a small built-in model only when the key has the first-party API-key form and no `ANTHROPIC_AUTH_TOKEN` is set, and to the main model in every other case (entries 16 and 28). Ryuzi sends a title request only to the Active Model's Provider with its configured helper model ([ADR 0007](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md), D5).
- **Origin display.** `--model` and `ANTHROPIC_MODEL` override a settings model without naming the origin anywhere on screen (entries 14, 15 and 26). F09 asks that a user can tell which setting applied; [ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md) (D16) delivers the origin display with the Active Model in M2.

### Inputs to settled decisions

These records are comparator observations; this ticket decides nothing.

- **D11** (whether `/login` and `/model` records enter the session and the history sent to a Provider), settled by [ADR 0013](../../../docs/adr/0013-command-records-are-not-turns.md): Ryuzi shows them in the transcript but never sends them. Wave 3 adds four observations of the comparator:
  - the session-only choice (``Set model to `Sonnet 5.5` for this session only``), its `Kept model as` record (entry 12) and the effort result (entry 13) are sent as history too;
  - so is the `Kept model as` record of a picker opened in a `--model` launch (entry 14);
  - in the cold case, the records go to the new model with no confirmation (entry 11);
  - in each request the records sit in the last user message before the prompt, each command name followed by its result. In all five cases a local-command caveat preceded the record that changed the model, and none preceded a `Kept model as` record.
  - Wave 4 adds: the session-only results with an effort (entry 18) and every `/effort` record, `Cancelled` and the unknown option included, are sent as history, each `/effort` record after a caveat (entry 19). A relaunch does not carry the previous session's records (entry 20).
  - Wave 7 adds: `/effort` records with an argument, `ultracode on` and `off` included, are sent as history after a caveat with the argument in `<command-args>`; with Ultracode on, the same user message also carries an attached `workflow-authoring` reference, and a system-role instruction follows (entry 24).
- **D5** (no model request before a submitted prompt), settled by [ADR 0007](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md): of the three key forms measured, the comparator's session-naming request goes to `claude-haiku-5-5` only with the `sk-ant-api03-` form, and to the main model with the other two (entry 16). Every earlier fixture's helper request was measured with an `sk-ant-api03-` key. Wave 7 adds that `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` override the key form, that `ANTHROPIC_AUTH_TOKEN` sends it to the main model with every form, and that print mode makes no session-naming request (entry 28).
- **D8** (credential precedence and consent), settled by [ADR 0010](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md): wave 7 measured the comparator's approval prompt that the ADR matches (entry 22). A declined changed key leaves no credential when none is saved, so the prompt is refused locally; the comparator remembers each answer as the key's last 20 characters, which the ADR's deliberate difference excludes.
- **D19** (start-up reachability check), settled by [ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md): the comparator's first run and every launch after an interactive `/logout` depend on that check (entries 22 and 27).
- **D7** (retry behaviors), settled by [ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md), which matches the unknown-ID fallback. The fallback is in entry 8: after one 404, a single non-streaming request goes to the same destination. With a persistent 404, both fail and the exit status is 1, with no further retry. Wave 3 adds no retry measurement; whether logout's second pair of remote-settings requests (entry 10) is a retry after the 403 is unidentified.

Unverified:

- every state in the blocked checkbox above, including logout with a stored credential;
- what the remote settings and policy endpoints return, and how a successful response changes behavior (nothing was forwarded upstream);
- the 300000 ms boundary itself, the one-hour TTL and a PreModelSwitch hook (entry 11);
- the "for this session only (base model: …)" picker line and what sets it (entry 12);
- a saved effort for a model that is not in effect, and a relaunch with a saved unsupported level (entries 20 and 25);
- a save with Max on an entry that does not support it (entry 25 measured xHigh);
- `/effort ultracode` with dynamic workflows turned off in `/config` (entry 24; static reading only);
- why closing the picker or the `/effort` panel ends the effort notice (entry 21; partial static reading);
- the helper model through a gateway or another provider, or with an account (entries 16 and 28);
- `--model` or `ANTHROPIC_MODEL` against local or managed settings, and an interactive 404 for an unknown ID (entry 26);
- Esc on the key approval dialog, the "Use custom API key" setting in `/config`, and a key from a settings file at the first run (entry 22);
- a launch after `/logout` with the reachability checks answered (entry 27);
- which key a request carries with both an environment key and an `apiKeyHelper`, and running the helper (entry 29);
- for four runs of entry 11 completed by the finisher, endpoint sampling before 268 to 277 s after launch;
- UDP and DNS traffic, and TCP connections shorter than the 25 ms sampling interval that bypass the proxy;
- colors, Windows Terminal itself, other sizes and the classic renderer.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## F04 register proposal (wave 7)

Proposed changes to the F04 section of `plans/compatibility-register.md`, for whoever integrates wave 7. Each item gives the full replacement or added text. Its links are relative to `plans/`, as they will be in the register, so they do not resolve from this ticket. Every claim in it comes from entries 22 to 29 and their fixtures; this ticket does not change the register.

1. Replace the paragraph that begins `**F04 entries characterized offline (comparator only):**` with:

   **F04 entries characterized offline (comparator only):** an API key profile with no account, on Windows. Every run used fresh profile, home, app data and temp directories under a probe root outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` in any ancestor, and a fresh random dummy key where a key was needed. A loopback guard held the proxy address 127.0.0.1:9 during each launch; it logged each request line and answered 403 without forwarding. Sampling the comparator's TCP endpoints every 25 ms showed nothing beyond loopback, and no run left a Credential Manager entry for the profile. `auth` and print cases were piped with stdin at EOF; print cases used the loopback [mock provider](../tools/mock-provider/README.md). Interactive cases ran in conpty-capture at 120x40 on conhost, in a profile seeded with completed onboarding, the key approved and the workspace trusted. Each entry ran twice in separate fresh profiles, and the runs agreed. The wave 3 rows, from `auth logout` on, used a guard held on the probe's own loopback port for the whole batch; for the `CONNECT` purpose that guard terminated TLS with a probe CA that only the comparator trusted, and forwarded nothing. The wave 4 rows, from the session-naming key form on, used a refusing guard on 127.0.0.1:19150 held for each batch, and compared Credential Manager target names before and after each launch. Their times count from the composer's first frame, the first output chunk that draws the composer, which is also the frame the boot-write rule counts from. The wave 7 rows, from the key approval on, used this task's guard on 127.0.0.1:19140, held for each batch. For the key approval it answered the first run's two reachability checks (`GET /api/hello` and `GET /v1/oauth/hello`) with 200 behind a TLS termination with a probe CA that only the comparator trusted, refused every other request and forwarded nothing; for the other wave 7 rows it refused every request. Those rows record credential headers by shape only (scheme, length, form and which supplied dummy they equal). A wave 7 pilot that is in no row selected a login method by mistake and opened the system browser, which reached its vendor's services beyond loopback; the C04 ticket's wave 7 comment records it.

2. Replace these nine rows of the F04 table (only the Limit cell changes):

   | [`auth status`, no credential](../fixtures/access/auth-status-no-key.json) | Two-space-indented JSON and LF on stdout: `loggedIn: false`, `authMethod: "none"`, `apiProvider: "firstParty"`, `analyticsDisabled`, the projects and configuration directories, `loginExpiresAt: null` and `consoleProfileSignInOffered: true`. Empty stderr, exit 1. The profile gets `.claude.json` and one backup; no request and no proxy attempt. | The configuration directory is the comparator's profile; Ryuzi reports its own ([ADR 0004](../docs/adr/0004-own-profile-and-environment-namespace.md), D2). Account and organization states are static reading only; a token and an `apiKeyHelper` are in the wave 7 rows. |
   | [`s` (this session only)](../fixtures/selection/model-picker-session-only-120x40.json) | `s` closes the picker and adds `⎿  Set model to Sonnet 5.5 for this session only`. The header changes; `settings.json` and `.claude.json` are not written. Reopened, the picker checks and focuses Sonnet, and Esc adds `Kept model as Sonnet 5.5`. The next turn goes to `claude-sonnet-5-5` with both records in its user message. The resume hint omits the session model. | The "base model" picker line is unmeasured. A relaunch after `s` is in the wave 7 rows. |
   | [Interactive `--model`](../fixtures/selection/launch-model-flag-120x40.json) | `--model claude-sonnet-4-6` or `--model sonnet` sets the header to the resolved label and shows no origin. `/status` shows `Model: claude-sonnet-4-6` or `sonnet (claude-sonnet-5-5)`. The picker marks the launched model; for the full ID it adds a sixth row with "Newer version available". The turn request uses the resolved ID with its catalog parameters. Nothing is saved, and the resume hint repeats `--model`. | A missing value was measured in print mode only. Unknown and provider-qualified IDs are in the wave 7 rows. |
   | [`ANTHROPIC_MODEL`, interactive](../fixtures/selection/env-model-120x40.json) | The variable wins over user and project settings and behaves step for step like the full-ID `--model` launch, with no origin shown; the resume hint omits it. Without the variable, a project-settings model is named under Ctrl+O as `Using Opus 4.6 (from .claude\settings.json) · /model`. No settings file is written. | `ANTHROPIC_MODEL` against local or managed settings is unmeasured. An alias, an unknown ID and the combination with `--model` are in the wave 7 rows. |
   | [Session-naming model by key form](../fixtures/selection/session-naming-key-form-120x40.json) | With an `sk-ant-api03-` key the interactive session-naming request goes to `claude-haiku-5-5`. With an `sk-ant-dummy-` or `sk-dummy-` key it goes to the main model, `claude-opus-5-5`, with `claude-code-20250219` added at the front of its beta list. The turn request, screens and files do not change. `-p --model haiku` and `-p` send the same single request with every form. Every earlier C04 driver used `sk-ant-api03-`, so each `claude-haiku-5-5` session-naming request in those fixtures is a helper request that depends on the key form; the `haiku` alias request and the `5. Haiku` picker rows do not. Each fixture's `keyForm` field says which. | The helper model through a gateway or another provider, or with an account, is static reading only. `ANTHROPIC_SMALL_FAST_MODEL`, `ANTHROPIC_DEFAULT_HAIKU_MODEL` and `ANTHROPIC_AUTH_TOKEN` are in the wave 7 rows. |
   | [Effort keys on a non-default entry](../fixtures/selection/model-picker-effort-nondefault-120x40.json) | Every entry shows `◐ Medium effort (default)` until an arrow key changes the level. The changed level, Max and its warning line included, then stays on every entry the focus reaches. Enter on Sonnet with xHigh writes `{"modelSettings": {"claude-sonnet-5-5": {"effortLevel": "xhigh"}}, "theme": "auto", "model": "sonnet"}`, adds `… saved as your default for new sessions with xhigh effort` and changes the header to `Sonnet 5.5 with xhigh effort`. The reopened picker shows `◉ xHigh effort` without "(default)". The turn goes to `claude-sonnet-5-5` with effort `xhigh`. | A save at a level the entry does not support is in the wave 7 rows. |
   | [`s` after the effort was changed](../fixtures/selection/model-picker-session-only-effort-120x40.json) | `s` adds `⎿  Set model to Opus 5.5 (default) for this session only with high effort`, then `… Sonnet 5.5 for this session only with xhigh effort`. Each changes the header and posts a new effort notice, but `settings.json` keeps its bytes and `.claude.json` gains no model or effort key. The reopened picker shows the session effort on every entry. The turn carries effort `xhigh`; the resume hint omits the model and the effort. | A relaunch after `s` is in the wave 7 rows. |
   | [`/effort`](../fixtures/selection/effort-command-120x40.json) | Without an argument, an Effort panel replaces the composer: a slider from low to max with `▲` at the level in effect, an Ultracode toggle on Tab, and `←/→ to adjust · s to use this session only · Enter to save · Esc to cancel`. The arrows clamp; at Max a warning line appears and Enter means "use this session only". Enter saves the level under the model ID, `s` applies it to the session, and Esc adds `⎿  Cancelled`. `/effort low` saves; `/effort max` is session only; `/effort auto` leaves `{}` for the model and drops the header suffix; `/effort bogus` lists the options and changes nothing. A changed level updates the header and posts a new notice, and the next turn carries it. Every `/effort` record is sent as history after a caveat. | `/effort ultracode` with dynamic workflows turned off is static reading only. `medium`, `high`, `xhigh` and `ultracode on`/`off`, Tab below Max and `s` at Max are in the wave 7 rows. |
   | [Relaunch after a save](../fixtures/selection/relaunch-after-model-effort-save-120x40.json) | After `/model` saved Sonnet with High, the next launch shows `Sonnet 5.5 with high effort` and the start-up notice `● high · /effort` from its first frame, and the picker checks Sonnet with `● High effort`. The turn goes to `claude-sonnet-5-5` with effort `high` and carries only that session's records. The second launch writes nothing to `settings.json`. | A saved effort for a model that is not in effect is unmeasured. A relaunch after `s` is in the wave 7 rows. |

3. Add these rows after the row `[A save while the start-up notice is shown]`, in this order:

   | [Approving an environment key](../fixtures/access/api-key-approval-relaunch-120x40.json) | At the first run with `ANTHROPIC_API_KEY` set, the onboarding asks `Do you want to use this API key?` after the theme step, showing `sk-ant-...` and the key's last 20 characters, with `No (recommended)` focused. The answer is stored as those 20 characters under `customApiKeyResponses.approved` or `.rejected` in `.claude.json`; the key itself is never written. Yes skips the login step, and every request carries the key in `x-api-key`. A relaunch with the same key asks nothing. A changed key is asked about again before the composer; declined, the prompt is refused locally with `Not logged in · Please run /login` and `ANTHROPIC_API_KEY not used here · …`, and no request is made, although the old tail stays approved. A removed key gives the same refusal without the second line. No at the first run leads straight to the login-method list, which offers no way on without a login; Ctrl+C twice exits 1, the onboarding stays incomplete, and every later launch restarts at the theme step. No credential target is added or removed. | The first run's reachability checks were answered by a loopback guard; Ryuzi makes none ([ADR 0021](../docs/adr/0021-no-start-up-reachability-check.md), D19). Esc on the dialog, the "Use custom API key" setting and a key from a settings file are unmeasured. Selecting a login method opens the system browser and was excluded. |
   | [Interactive `/status` and `/logout`](../fixtures/access/status-and-logout-interactive-120x40.json) | `/status` shows `Auth token: none` and, only with an environment key, `API key: ANTHROPIC_API_KEY`. `/logout` clears the screen, prints `Successfully logged out from your Anthropic account.` and exits 0, with or without a credential. Unlike `auth logout`, it removes the key approvals and sets `hasCompletedOnboarding` to false; the trusted workspace and `settings.json` stay. The next launch therefore starts the first-run onboarding; with its reachability checks refused it shows `Unable to connect to Anthropic services` and exits 1. No credential target is added or removed. | The `Unable to connect` path is the comparator's start-up reachability check, which Ryuzi does not make ([ADR 0021](../docs/adr/0021-no-start-up-reachability-check.md), D19). A launch after `/logout` with the checks answered is unmeasured; logout with a stored credential is blocked. |
   | [`auth` with a token or an `apiKeyHelper`](../fixtures/access/auth-token-and-key-helper.json) | With `ANTHROPIC_AUTH_TOKEN`, `auth status` reports `authMethod: "oauth_token"` and no `apiKeySource`; `--text` prints `Auth token: ANTHROPIC_AUTH_TOKEN`. With an `apiKeyHelper` setting it reports `api_key_helper` and `apiKeySource: "apiKeyHelper"` (`Auth token: apiKeyHelper`). With the helper and an environment key, `authMethod` stays `api_key_helper` while `apiKeySource` is `ANTHROPIC_API_KEY`, `--text` prints both lines, and the remote-settings `CONNECT` attempts follow (2 for JSON status and 4 for logout; `--text` can make a third just before exit, so it makes 2 or 3). Every case exits 0 with empty stderr; logout prints the usual message and leaves the token, the key and the helper setting in place. The helper never ran, no credential target changed, and no output contained any part of a secret. | Which key a request carries with both a key and a helper, and running the helper (through the shell and gated on trust, by static reading), are unmeasured. |
   | [Relaunch after `s`](../fixtures/selection/relaunch-after-session-only-120x40.json) | After `s` chose Sonnet, with or without High, the next launch shows `Opus 5.5` and the start-up notice `◐ medium · /effort`, the picker checks Default with `◐ Medium effort (default)`, and the turn goes to `claude-opus-5-5` with effort `medium`. Neither launch writes `settings.json` or a model or effort key to `.claude.json`. | — |
   | [`/effort` levels and Ultracode](../fixtures/selection/effort-levels-and-ultracode-120x40.json) | `/effort medium`, `high` and `xhigh` each save the level under the model ID and apply it; even `medium`, the default, adds `with medium effort` to the header. `/effort ultracode on` and `off`, and Tab in the panel, switch Ultracode for the session only and keep the level (`Effort stays xhigh.`). With it on, the logo, the effort notice and the composer rule are marked, and each turn carries an attached workflow reference and a system-role instruction; model, effort, beta list and tools do not change. Tab below Max turns Enter into "use this session only", and `s` at Max applies Max for the session although the Max footer does not list `s`. Esc keeps Ultracode as it was; nothing here writes settings except the three arguments. | `/effort ultracode` with dynamic workflows turned off is static reading only. |
   | [A save at an unsupported level](../fixtures/selection/effort-save-unsupported-level-120x40.json) | With `--model claude-sonnet-4-6`, which the catalog gives low, medium, high and max, both the picker (xHigh carried onto its entry) and `/effort xhigh` save `"effortLevel": "xhigh"` for that ID and report xhigh. The header says `with high effort`, the picker shows `● High effort (default)`, and the turn is sent with effort `high`. The picker also saves `"model": "claude-sonnet-4-6"`, the full ID. The `/effort` panel for this model has no Ultracode toggle. | Max on such a model, and a relaunch with the saved level, are unmeasured. |
   | [Unknown, provider-qualified and alias model values](../fixtures/selection/launch-model-unknown-qualified-alias-120x40.json) | `--model` and `ANTHROPIC_MODEL` behave alike; only the resume hint repeats `--model`. An unknown ID is shown as given with `⚠ Model "<id>" isn't recognized · context assumed to be 1m tokens · …`, listed in the picker as `Custom model` and sent unchanged with effort `high` and `max_tokens` 32000. `anthropic::claude-sonnet-4-6` is shown as `Sonnet 4.6`, gets that model's catalog parameters and is sent as the whole string. `ANTHROPIC_MODEL=sonnet` resolves like `--model sonnet`, and `--model` wins over `ANTHROPIC_MODEL`. No screen names the origin, and nothing is saved. | Against local or managed settings, and an interactive 404, are unmeasured. |
   | [Session-naming model under the helper variables](../fixtures/selection/session-naming-helper-variables-120x40.json) | Interactively, `ANTHROPIC_SMALL_FAST_MODEL` or `ANTHROPIC_DEFAULT_HAIKU_MODEL` sends the session-naming request to the named ID for every key form, with effort `high` and `max_tokens` 32000. With `ANTHROPIC_AUTH_TOKEN` it goes to the main model for every key form, `sk-ant-api03-` included; requests carry `Authorization: Bearer` with the token, plus `x-api-key` when a key is set, and with both set the start screen warns that auth may not work as expected. Print mode makes one request to the main model and no session-naming request in every case, with no warning. | Gateways, other providers and accounts are static reading only. |

4. Replace the block `**Differences under ADR 0001.**` and its list with:

   **Differences under ADR 0001.** These are recorded against the [parity decision](../docs/adr/0001-parity-contract.md), not matched:

   - Status reports one provider and one credential source, and `/login` offers the comparator's own account types and clouds. Ryuzi reports and adds access per Provider (`/login [provider]`).
   - The `/model` entries, labels, prices, alias resolution and per-model request parameters come from a built-in catalog. Ryuzi has no built-in list: it offers Provider-catalog or configured IDs and sends the chosen ID unchanged.
   - The comparator saves the alias (`"model": "sonnet"`), not an ID; from the `6.` entry of a `--model` launch it saves the full ID. Ryuzi's aliases exist only through a Provider catalog or user configuration ([ADR 0003](../docs/adr/0003-substitute-identity-in-root-help.md), D1, settled).
   - The comparator does not parse `provider::model`: it shows a qualified ID under a catalog label found inside it, applies that entry's parameters and sends the whole string. Ryuzi routes it to the named Provider and sends only the model part.
   - The populated-session confirmation is about cache and cost and appears within one Provider, and once the cache has gone cold the comparator switches with no confirmation at all. Ryuzi requires informed consent before history goes to a different Provider, whatever the cache state.
   - Effort levels, their default, `max_tokens` and the saved effort keyed by model ID come from the built-in catalog. Ryuzi has none. The comparator also saves and reports a level the model does not support and then sends the model's default; F09 asks that a user can tell which setting applied.
   - The comparator chooses the session-naming model from two environment variables, the credential kind and the key's form: a variable's ID if set, a small built-in model for a first-party API key, the main model otherwise. Ryuzi sends a title request only to the Active Model's Provider with its configured helper model ([ADR 0007](../docs/adr/0007-no-model-request-before-a-submitted-prompt.md), D5).
   - The comparator asks once per environment key and remembers the answer as the key's last 20 characters in its profile. Ryuzi asks the same way but stores no part of the key, not even to remember the answer ([ADR 0010](../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md), D8). A key declined at the comparator's first run leaves its onboarding blocked behind its own account login; Ryuzi's per-Provider login is fixed with its entry ([ADR 0014](../docs/adr/0014-providers-and-subscription-login.md)).
   - The comparator logs out of its one account with one message. Interactive `/logout` also clears the key approvals and resets the onboarding, `auth logout` keeps both, and neither removes an environment token, key or `apiKeyHelper` setting. Ryuzi manages access per Provider; what logout removes and prints per Provider is fixed with its entry.
   - With a key, the comparator fetches remote managed settings and policy limits from its vendor (the `CONNECT` row), also when the key comes with an `apiKeyHelper`. Ryuzi never makes such a request to any Provider or gateway ([ADR 0016](../docs/adr/0016-no-remote-managed-settings-or-policy-requests.md), D14).

5. Replace the paragraph `**Discrepancy with the glossary.**` with:

   **Discrepancy with the glossary.** Signing in and choosing a Model are not conversation turns, but the comparator records `/login` and `/model` as user-role records in the session file, and the next request carried both `/model` records, the cancelled one included. Settled as a deliberate difference by [ADR 0013](../docs/adr/0013-command-records-are-not-turns.md) (D11): Ryuzi shows them in the transcript but stores them as non-turn events and never sends them. In that session each prompt also added a session-naming request to a small model ([ADR 0007](../docs/adr/0007-no-model-request-before-a-submitted-prompt.md), D5). Wave 3 adds that the session-only choice, its `Kept model as` record, the effort result and the record of a picker opened in a `--model` launch are sent as history too, and that after the cache has gone cold the records go to the new model with no confirmation. Wave 4 adds that every `/effort` record is sent as history after a caveat, `Cancelled` and an unknown option included, and so are session-only results with an effort; a relaunch does not carry the previous session's records. Wave 7 adds that `/effort ultracode on` and `off` records are sent as history after a caveat like every `/effort` record, and that with Ultracode on each turn also carries an attached workflow reference and a system-role instruction. With a key present, `auth status` and `auth logout` make `CONNECT api.anthropic.com:443` attempts even with nonessential traffic off; wave 3 identified them as the remote managed-settings and policy-limits requests in the `CONNECT` row above.

6. Replace the paragraph that begins `Evidence: \`auth status\` without a credential` with:

   Evidence: `auth status` without a credential `5768873e-dbbf-43a3-aaae-a30213185fe5`; with an environment key `0e2d3a4f-74eb-4f71-8929-722b702a1f20`; `--text` `fe3849e1-2c18-4d6c-8f56-cbca48d7e7d1`; `/login` cancelled `8e996f5c-5c7d-4573-9be5-a11656dd72ee`; `/model` in an empty session `b385672f-451e-4b8a-8dec-211c9d3b404d`; in a populated session `d78c4f44-1573-4b10-8db9-bb99d01f587f`; `--model` with a full ID `5780e890-c19f-45c3-9e7d-59b89f2e4936`; with an alias or unknown ID `57e29576-c1f7-425c-9407-66ed6c0a918f`. Wave 3: `auth logout` `91ea82dd-b939-41fa-a8cf-c167492f0f6f`; the `CONNECT` purpose `549f9f72-77f9-4dbb-8e96-73bda4656476`; cold cache `082dfa90-0a76-4449-8d9b-5dabbfafa977`; session only `9858189d-eb93-4818-a7f3-99b03b2be7ce`; effort keys `724fb162-03ae-4292-8fa0-0d299f6eeaab` and the notice after the save `b5f5084e-0f5f-4d83-8961-26b3af2287d3`; interactive `--model` `f4e0d346-6809-49f6-a4a3-de69debb4a69`; `ANTHROPIC_MODEL` `df24dfe1-abb2-43dd-90ec-a7bc750fc4a0`. Wave 4: key form `c3f62b8b-0506-4dbe-af53-049ee164aba1` and its print control `200bc685-57b2-4436-95ad-1cba6ef1e8b8`; non-default entry `7a76ee6a-61e9-414c-a63c-a6eaaf885ce5`; `s` with an effort `fe86b1fd-80b9-41d6-a477-9bdf518b4fe3`; `/effort` `e9325cf3-6717-42a5-8ebe-851cb6f939f2`; relaunch after a save `0da9f51c-5687-4a1f-8d67-3f01ca65c1a4`; a save during the start-up notice `a0d7cb95-16b1-4243-ac95-f162c9e8a72b`; first-frame time reference `9f0046b3-c1e5-4051-8417-56bbd5798a77`. Wave 7: environment-key approval `7f4469cd-9096-4a6a-b63e-a61f2a34e6ca`; relaunch after `s`, `/effort` levels and Ultracode, and a save at an unsupported level `6fb4c80b-3339-4239-bbba-d423e2e38fd7`; unknown, provider-qualified and alias model values, and interactive `/status` and `/logout` `333b4f01-4c0e-4acd-9c24-b9bbba3275be`; the helper variables `d7176ede-1d6a-4da0-a72b-40143f15fb88`; `auth` with a token or an `apiKeyHelper` `03ede2a6-4259-424a-8b70-f12c675b8ee3`, with the key-and-helper case re-measured in `6338283a-826e-4835-a9d4-417030facf0b`. Open:

7. Keep the **Blocked** item of the Open list and replace its `Unverified:` item with:

   - Unverified: what the remote settings and policy endpoints return; UDP and DNS traffic, and TCP connections shorter than the 25 ms sampling interval; colors, Windows Terminal itself, other sizes and the classic renderer; why closing the picker or the panel ends the effort notice; Esc on the key approval dialog, the "Use custom API key" setting and a key from a settings file; which key a request carries with both an environment key and an `apiKeyHelper`, and running the helper; a launch after `/logout` with the reachability checks answered; `/effort ultracode` with dynamic workflows turned off; Max on a model without it, a relaunch with a saved unsupported level, and a saved effort for a model that is not in effect; `--model` or `ANTHROPIC_MODEL` against local or managed settings, and an interactive 404; the helper model through a gateway or another provider, or with an account.

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the offline entries above, with their 4 fixtures under `fixtures/access/` and 4 under `fixtures/selection/`.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The independent verifier reproduced all 8 at `3051146` (`ead9183b-…`). The Credential Manager clean-up rests on the author's and the verifier's reports (wave 2 report, finding 5).
  - Still open: the unchecked Measurement items above.
- 2026-12-07, integration under owner delegation: `c04/w3-c04-logout-picker-keys-and-connect` (`84adc38`) was merged into `main` with `--no-ff` as `76904eaa72402497252c275bcaf5f0f3472d79a1`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests, and every fixture parses.
  - Integrated: entries 9–15, with their 2 fixtures under `fixtures/access/` and 5 under `fixtures/selection/`. The [register](../../../plans/compatibility-register.md) and the M0 exit cell of the [delivery map](../../../plans/README.md) list them. Their D-number references now cite the ADRs that settle them.
  - These record the comparator's behavior; they are not a Ryuzi delivery. Round 1 (`e6af4e13-…`) ran all seven cases at `6d37d91`; rounds 2 (`2c95ffbb-…`) and 3 (`bb72a125-…`) re-ran the effort fixture, the only one changed after round 1, and round 3 confirmed it at `84adc38`. No fixture was rejected. The six unchanged fixtures were last re-run in round 1 (wave 3 report, findings 6 and 7).
  - Corrected with the integration: the evidence-hygiene line under the probe conditions said the wave-2 directories still held the host name and the driver scripts the real-profile search terms. The D9 pass of 2026-12-06 had already redacted both and recorded each change in a `REDACTIONS.md`; the line now says so.
  - Accepted with the integration and left for wave 4: the effort fixture's "after the composer was first seen" counts from the settled composer step, 1.1 to 1.8 s after the first frame that the boot-write rule uses (wave 3 report, finding 7).
  - Still open: the blocked Measurement item above (account states).
- 2026-12-07, wave 4 characterization on `c04/w4-effort-time-ref-and-key-form`, not integrated:
  - Measured: entries 16 to 21, with 6 new fixtures under `fixtures/selection/`. Entry 13's times are restated from the composer's first frame (finding 7 above), and the seven fixtures of entry 16 gained a `keyForm` field.
  - Evidence `9f0046b3-c1e5-4051-8417-56bbd5798a77` holds the first-frame analysis of the earlier effort captures and of this wave's captures; it re-reads the earlier captures and changes none of them.
  - The comparator's hash matched the pin before the first probe and after the last. No run added or removed a Credential Manager target, sent a request to the proxy or connected beyond loopback.
  - These record the comparator's behavior; they are not a Ryuzi delivery.
- 2026-12-07, integration under owner delegation: `w4/tip` (`033ad69`), which carries `c04/w4-effort-time-ref-and-key-form` (`98a9df6`) and the [wave 4 report](../waves/w4.md), was merged into `main` with `--no-ff` as `3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9`, without conflict. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, with the ignored pseudo-console and live print lanes; both tools pass fmt, Clippy with `-D warnings` and their tests; and every fixture and clearance parses.
  - Integrated: entries 16–21, with their 6 new fixtures under `fixtures/selection/`; entry 13's times restated from the composer's first frame, which settles the item the previous integration left for wave 4; and the `keyForm` field in the seven fixtures of entry 16. The [register](../../../plans/compatibility-register.md) and the M0 exit cell of the [delivery map](../../../plans/README.md) list them.
  - These record the comparator's behavior; they are not a Ryuzi delivery. Round 1 (`e43ddf20-…`) at `98a9df6` confirmed all 13 new and changed fixtures and rejected none (wave 4 report, outcome table).
  - Still open: the blocked Measurement item above (account states), and the items the wave 4 report lists as not yet measured: a relaunch after `s`; `/effort` with `medium`, `high`, `xhigh` or `ultracode`, Tab below Max and `s` at Max; a save at an unsupported level, and why closing a panel ends the notice; and the helper model under `ANTHROPIC_SMALL_FAST_MODEL`, `ANTHROPIC_DEFAULT_HAIKU_MODEL` or `ANTHROPIC_AUTH_TOKEN`.
- 2026-12-07, wave 7 characterization on `c04/w7-c04-relaunch-effort-helper-approval`, not integrated:
  - Batch 1 measured entry 22, with 1 new fixture under `fixtures/access/`, evidence `7f4469cd-9096-4a6a-b63e-a61f2a34e6ca`.
  - Batch 2 measured entries 23 to 25, with 3 new fixtures under `fixtures/selection/`, evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`.
  - Batch 3 measured entries 26 and 27, with 1 new fixture under `fixtures/selection/` and 1 under `fixtures/access/`, evidence `333b4f01-4c0e-4acd-9c24-b9bbba3275be`.
  - Batch 4 measured entry 28, with 1 new fixture under `fixtures/selection/`, evidence `d7176ede-1d6a-4da0-a72b-40143f15fb88`.
  - Batch 5 measured entry 29, with 1 new fixture under `fixtures/access/`, evidence `03ede2a6-4259-424a-8b70-f12c675b8ee3`.
  - The comparator's hash matched the pin before the first probe and after the last. Apart from the pilot below, no run added or removed a Credential Manager target or connected beyond loopback. Only the runs that needed it reached the guard: the reachability checks of entries 22 and 27, and the remote-settings attempts of entry 29. Each batch was committed only after all its runs had finished, been compared and been exported. Batches 2 to 5 ran in parallel streams on the same guard, so batch 2 started before batch 1 was committed.
  - Each evidence directory has a `REDACTIONS.md`: the machine host name was replaced in the profile and session files, and the scan for the account name, the home path and real-profile names found nothing after redaction. As in earlier waves, the raw scenario files and mock logs keep the random dummy key and token values. No fixture or ticket text records a value, only its shape.
  - The F04 register proposal is in [F04 register proposal (wave 7)](#f04-register-proposal-wave-7); `plans/compatibility-register.md` is not changed on this branch.
  - Incident in a pilot of entry 22 (evidence `7f4469cd-…`, directory `pilot-no`, with a note). After No, the pilot's next step sent Enter without waiting for a known screen. That selected "Claude account with subscription" on the login-method list. The comparator printed a sign-in URL and called `rundll32` to open it, which started the system browser under the probe's app-data directory. The browser created a fresh profile there and, judging by a seed file it wrote, reached at least one of its vendor's services beyond loopback. Whether it loaded the sign-in URL is unknown. No credential was entered and no sign-in completed. The browser had exited when checked 40 s later; its profile directory and the run's copy of the probe directories were deleted. This breaks the rule that nothing goes beyond loopback, and is reported as such. Since then every Enter waits for the screen it is meant for, and no driver sends Enter, Space or a digit on the login-method list.
  - These record the comparator's behavior; they are not a Ryuzi delivery.
  - Still open: the blocked Measurement item above (account states), and the wave 7 items in the Unverified list.
- 2026-12-07, wave 7 corrections after verification, on `c04/w7-c04-relaunch-effort-helper-approval`, not integrated:
  - The independent verifier (evidence `1e8cc4fe-26fb-4ff6-8504-f39e89990183`) checked `985184431377d0ec1974a656d86ab8891c3c00e5` and rejected two fixtures. The other six matched within their normalizations.
  - Rejected: `auth-token-and-key-helper` gave `auth status --text` with the key and helper a fixed `proxyRequests` of 2. The verifier logged 3 request lines in all four of its runs. Batch A of the re-measurement (evidence `6338283a-826e-4835-a9d4-417030facf0b`) ran only the key-and-helper case, with the same conditions and the comparator's hash checked against the pin first. `--text` logged 3 request lines in 6 runs and 2 in 4. Each third line was `CONNECT api.anthropic.com:443` and came 61–69 ms after the first two; the pipes closed 74–90 ms after the first line. JSON status logged 2 in 5 of 5 runs and logout 4 in 5 of 5. Those 10 `--text` runs used a guard that reads each request head as soon as the connection opens. The 03ede2a6 guard looked up the client process first. Run with that guard, 16 more `--text` runs all logged 2, and in 7 of them a third connection was reset by the exit before its head was read. That explains the 2 in both author runs. The fixture now gives `--text` a range of 2 or 3 request lines and says when the third comes, with a `correction` note. Entry 29 and the proposed register row say that `--text` can make a third attempt just before exit. Times are observed, not compared.
