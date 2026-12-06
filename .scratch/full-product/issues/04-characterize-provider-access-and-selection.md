# C04: Characterize Provider access and selection

ID: C04

Status: ready-for-agent

Milestone: M0

Families: F04

Seams: S3, S6

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for the offline access and selection entries below. Account states and later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Compare access status, cancelled login and model discovery in empty vs populated Sessions.

- [x] Record access vs selection separately. Mark multi-provider differences against the [parity decision](../../../docs/adr/0001-parity-contract.md); never submit a real key to a fixture. Done for an API key profile without an account, offline, on Windows: access in `fixtures/access/`, selection in `fixtures/selection/`. Each fixture's `multiProvider` field names its difference.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [ ] Measure the access states that need a real account: a signed-in Claude account, a key stored by a completed Console login, and organization restrictions on login methods or models. Blocked by: authorized real accounts, which the probe rules exclude (no real credentials; see "To open M2" in the wave 1 report).
- [ ] Measure two states this offline profile can reach: `auth logout` with no stored credential, and `/model` in a populated session opened after the prompt cache has gone cold. No decision or account blocks them; they were not attempted and are unverified. The cold case needs `/model` more than the cache TTL after the last reply, which is 300000 ms for this profile (entry 6).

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
   - Observed: two `CONNECT api.anthropic.com:443` attempts went to the proxy in each run and got 403. The output did not wait for them. Their purpose is unidentified.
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
   - Static reading, not measured: the confirmation appears only while the cache is warm (less than the TTL since the last reply, request or cache renewal), when output tokens are above 0 and no switch was confirmed at the current count, and when the target is a different model from the current one and from the last reply's. The TTL here is 300000 ms: the main-thread requests carried `cache_control` without a `ttl`, the 5-minute default. The bundle uses 3600000 ms when the one-hour TTL applies to the REPL main thread. Only `/model` about 3 s after the reply was measured.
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

### Multi-provider differences (ADR 0001)

- **Provider list.** Status reports one provider and one credential source, and `/login` offers the comparator's own account types and clouds. Ryuzi reports and adds access per Provider (`/login [provider]`).
- **Built-in models.** The `/model` entries, labels, prices and alias resolution come from a built-in catalog, and so do the request parameters per model. ADR 0001 forbids a built-in list: Ryuzi offers Provider-catalog or configured IDs and sends the chosen ID unchanged.
- **Saved value.** The comparator saves the alias (`"model": "sonnet"`), not an ID. The alias wording is open under D1.
- **Provider-qualified IDs.** The comparator does not parse `provider::model`; Ryuzi routes it to the named Provider and sends only the model part.
- **Consent.** The populated-session confirmation is about cache and cost and appears within one Provider. ADR 0001 requires informed consent before history goes to a different Provider. The comparator also sends `/model` and `/login` command records as conversation history, and a session-naming request with each prompt to a small model (compare D5 and the glossary's "choosing a Model is not a turn").

Unverified:

- every state in the two open checkboxes above;
- the purpose of the `CONNECT api.anthropic.com:443` attempts made when a key is present, since TLS was not terminated;
- UDP and DNS traffic, and TCP connections shorter than the 25 ms sampling interval that bypass the proxy;
- colors, Windows Terminal itself, other sizes and the classic renderer;
- `s` (this session only) and the effort keys in the picker;
- interactive `--model` and `ANTHROPIC_MODEL`.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the offline entries above, with their 4 fixtures under `fixtures/access/` and 4 under `fixtures/selection/`.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The independent verifier reproduced all 8 at `3051146` (`ead9183b-…`). The Credential Manager clean-up rests on the author's and the verifier's reports (wave 2 report, finding 5).
  - Still open: the unchecked Measurement items above.
