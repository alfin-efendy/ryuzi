# Verification: F14 Hosted capabilities

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository. It merged the integration tip first, which holds the amended root spec (product-parity/D45, D46) and the approved families F01 to F09, and applied the run's ownership rules of 2026-12-18 and the owners named for the items listed by two families.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` was searched as fixed text in the chunk it names. Before the fixes, 10 of the 489 surface quotes were missing (mismatch 1); after them, 43 quotes in `spec.md` and 526 in the surface list, none missing.
- The twelve items that the run's notes give to F14 (`CLAUDE_CODE_CCR_EARLY_PLUGINS_SYNC`, `CLAUDE_CODE_CCR_EARLY_SKILLS_SYNC`, `CLAUDE_CODE_CCR_ONE_PLUGIN_LOAD_PER_RELOAD`, `syncClaudeAiPlugins`, `syncClaudeAiSkills`, `/cloud-plugins`, `/__remote-workflow`, `CLAUDE_CODE_SEND_FEEDBACK`, `DISABLE_BUG_COMMAND`, `DISABLE_FEEDBACK_COMMAND`, `/bug`, `/feedback`) were looked up in the surface list. Each is a row, owned by R3, R21, R10, R29 or R28.
- The surface lists of every family folder on the integration tip were compared with this one by kind and item. No F14 item is in another family's list.
- ADR 0038 was read in full before each withdrawn row that cites it was accepted (mismatch 2).
- The gates of `/access`, `/use-case` and `/ultraplan` were traced to the flag client in `chunk-48dbct1s.js` (mismatch 3).
- The input schemas of the five tools that the draft left unread were traced through `chunk-68anj0wf.js` and `chunk-pd563078.js` (mismatch 4).
- The current state was read against `apps/cli/src/adapters/input/cli/hidden.rs`, `crates/ryuzi-engine/src/domain/command.rs`, `apps/cli/src/adapters/input/tui/composer.rs` and `crates/ryuzi-engine/src/adapters/output/git/local/probe.rs`.

## Rows checked

All 39 requirement rows of the draft, the current state and the decision rows D3 and D5.

| Row (draft id) | Checked against | Result |
|---|---|---|
| R1 | `chunk-sk23fbq3.js`: `.command("remote-control",{hidden:!0}).alias("rc")`; `chunk-w5hzhzjk.js`: `remoteControlAtStartup` and `disableRemoteControl` | matches |
| R2 | `chunk-ht86dyvc.js`: `--cloud`, `--remote`, `--environment`, `--pool` ("Deprecated alias for --environment"), `--ref`, `--on-branch`, `--forward-home-settings`, `--correlation-id`, `--metadata`; the `remote` setting | matches |
| R3 | `chunk-apeq4vjx.js`: `/session` with the alias `remote`, `/cloud-plugins`; `chunk-gw03y702.js`: the `CCR_*` names | matches |
| R4 | `chunk-apeq4vjx.js`: `/teleport` "Resume a cloud session"; `--teleport` | matches |
| R5 | `chunk-hj4h3m2c.js`: `/web-setup` | matches |
| R6 | `chunk-w5hzhzjk.js`: `autoUploadSessions` "Mirror local sessions to claude" | matches |
| R7 | `chunk-gv6z86c7.js` and `chunk-e373c4n5.js`: nine `self_hosted_runner_*` tools | matches |
| R8 | `chunk-ht86dyvc.js`: `--attach-serve` "Attach a serve-only helper to a bound cloud sess" | matches |
| R9 | `chunk-w5hzhzjk.js`: `remoteMessageReceipts` takes `on`, `always`, `off` | matches |
| R10 | `chunk-apeq4vjx.js`: `/__remote-workflow` "Run the workflow script delivered in this session environment (server-launche" | matches |
| R11 | `chunk-706v46py.js`: ReadCloudSession's `searchHint` | matches |
| R12 | `chunk-x036jae9.js`, `chunk-706v46py.js`, `chunk-venzgyty.js`: RemoteTrigger, ReadNotifications, FetchInboxMessage | matches |
| R13 | `chunk-sk23fbq3.js`: `.command("ultrareview [target]")` and its nine options | matches |
| R14 | `chunk-apeq4vjx.js`: `/autofix-pr` | matches |
| R15 | `chunk-sk23fbq3.js`: `gateway` with `--config` required and `--check` | matches |
| R16 | `chunk-apeq4vjx.js`: `/artifacts`; `chunk-ht86dyvc.js`: `--watch-artifact` | matches |
| R17 | `chunk-yx0ap946.js`, `chunk-z9depvrm.js`, `chunk-d4xh1e67.js`: Artifact, ArtifactComments, ArtifactData, ArtifactCheck, AppifactRepl | mismatch 1, mismatch 4 |
| R18 | `chunk-pd563078.js`, `chunk-56zj0e8g.js`: Projects, SendToProject, SendToProjectContext | mismatch 1, mismatch 4 |
| R19 | `chunk-706v46py.js`, `chunk-apeq4vjx.js`, `chunk-3xbbwbcr.js`: memory_list, memory_read, memory_write | mismatch 1 |
| R20 | `chunk-706v46py.js`: ShareOnboardingGuide, ShowOnboardingRolePicker | matches |
| R21 | `chunk-w5hzhzjk.js`: `syncClaudeAiPlugins`, `syncClaudeAiSkills`; `chunk-cdj79em6.js`, `chunk-qt883htc.js`: SuggestSkills, SuggestPluginInstall, PublishPlugin | matches |
| R22 | `chunk-5gpk7yzd.js`: propose_skills | matches |
| R23 | `chunk-ektfr72p.js`, `chunk-yy4gj6ra.js`, `chunk-yc83x6z9.js`: ListConnectors, SearchMcpRegistry, SuggestConnectors | matches |
| R24 | `chunk-apeq4vjx.js`: `/chrome`; `chunk-ht86dyvc.js`: `--chrome`, `--no-chrome`; `chunk-gj0z18zb.js`: `"edit-chrome-settings",{hidden:!0}` | matches |
| R25 | `chunk-apeq4vjx.js`: `/mobile` with the aliases `ios` and `android` | matches |
| R26 | `chunk-wa3pvff1.js`: PushNotification's `isEnabled` reads `tengu_kairos_push_notifications` with a default from `CLAUDE_CODE_REMOTE` | matches |
| R27 | `chunk-apeq4vjx.js`: `/voice` with `argumentHint:"[hold|tap|off]"`; the `voice` setting | matches |
| R28 | `chunk-apeq4vjx.js`: `/feedback` and `/bug`; `chunk-gw03y702.js`: `DISABLE_BUG_COMMAND`, `DISABLE_FEEDBACK_COMMAND` | matches |
| R29 | `chunk-w5hzhzjk.js`: `feedbackDrafts` takes `notify`, `quiet`, `off`; SendFeedback's schema | mismatch 1 |
| R30 | `chunk-w5hzhzjk.js`: `allowedAdminConsoleOrgUUIDs` | matches |
| R31 | `chunk-ht86dyvc.js`: `--file` "Files to download at startup" | matches |
| R32 | `chunk-w5hzhzjk.js`: `otelHeadersHelper`; `chunk-6jpmprpd.js`: `CLAUDE_CODE_ENABLE_TELEMETRY` | matches |
| R33 | ADR 0038: `/privacy-settings` is in its off-for-setup list | matches |
| R34 | ADR 0038: a visible command that only serves the vendor's hosted service | matches |
| R35 | ADR 0038: `/install-github-app` and `/install-slack-app` are in its list; `DISABLE_INSTALL_GITHUB_APP_COMMAND` only turns the command off, as f04/R43's variable does | matches |
| R36 | ADR 0038: covers the three commands, not the subcommand, the tools or the variables | mismatch 2 |
| R37 | ADR 0038: `/radio` is named; `/stickers` is a command of the same kind | matches |
| R38 | product-parity/D1; `chunk-gw03y702.js`: `DISABLE_ERROR_REPORTING`, the `ANT_OTEL_*` names | matches |
| R39 | `chunk-apeq4vjx.js`: the three `isEnabled` gates; `chunk-48dbct1s.js`: the flag client | mismatch 3 |
| Current state | `apps/cli/src/adapters/input/cli/hidden.rs`: `Error: {option} is not available in Ryuzi.`; `crates/ryuzi-engine/src/domain/command.rs`: the 27 unlisted names and `HOSTED` (`feedback`, `mobile`, `radio`); `apps/cli/src/adapters/input/tui/composer/enter_run_menu.rs`: `/{name} is not available in Ryuzi.`; `crates/ryuzi-engine/src/adapters/output/git/local/probe.rs`: removes `OTEL_` and `ANT_OTEL_` | matches |
| D3, D5 | ADR 0038; product-parity/D46 | mismatch 2, mismatch 3 |

## Mismatches and fixes

1. **Ten quotes with the wrong quote mark.** The reference writes a backtick where the quotes of `/ultraplan`, `ArtifactCheck`, `memory_read.store`, `memory_write.store`, `memory_write.if_version`, the three `health_port` keys of the self-hosted runner tools, `SendFeedback.details` and `SendToProject.proposal` have `'`. Fixed: each quote now ends before the template string, for example `store:n().describe(`, in the surface rows.
2. **ADR 0038 covers commands only.** It reports a visible or hidden built-in command that serves the vendor's hosted service as unavailable. It names `/privacy-settings`, `/install-github-app`, `/install-slack-app`, `/design-login` and `/radio`, and its rule covers `/passes`, `/stickers`, `/design-consent`, `/design-revoke`, `/access` and `/use-case`. It says nothing of a subcommand, a tool or a variable, and no other ADR withdraws them. Fixed: R36 keeps the three design commands; the hidden `design-login` subcommand with its two options, the ClaudeDesign and DesignSync tools with their 14 input keys, and `CLAUDE_CODE_DESIGN_OAUTH_CLIENT_ID` and `CLAUDE_CODE_ENABLE_DESIGN_SYNC` move to the new row R41, `deferred: server and web-app phase` (product-parity/D19), like every other tool of the vendor's hosted services (spec D9). D3 now says that ADR 0038 covers commands, and that a variable that only turns a withdrawn command off goes with it, as f04/R43's does.
3. **`/access`, `/use-case` and `/ultraplan` are not disabled for every user.** Their gates read flags of the vendor's service: `S("tengu_rustling_rainbow",!1)===!0`, `QV()`, which reads `tengu_federated_possum`, and `Ewe()`, which reads `tengu_ultraplan_config`. The flag client of this build takes no local override (`getEnvironmentOverrides(){return null}`, `readConfigOverrides(){return}`), so no user or script can turn them on, but the vendor's service can turn them on for some accounts. product-parity/D46 withdraws only what the reference disables for every user. Fixed: R39 now holds `/access` and `/use-case`, which serve only the vendor's account, as `not-copied: vendor-hosted, ADR 0038`; `/ultraplan` and `ULTRAPLAN_PROMPT_FILE` move to the new row R40, `deferred: server and web-app phase` (product-parity/D17), with the cloud Sessions. D5 and the ownership note on scopes say so.
4. **Input keys of five tools resolved.** The reference states them: Projects (10 keys: `method`, `path`, `content`, `local_path`, `present_to_user`, `if_version`, `query`, `n`, `original`, and `edits` from the `To` extension) in `chunk-pd563078.js`; ArtifactComments (8), ArtifactData (12) and ArtifactCheck (2) from the builders `te`, `se` and `ne` of `chunk-68anj0wf.js`, which the `inputSchema` variables `rKl`, `sKl` and `iKl` call. Artifact has no `inputSchema` in the reference; its actions map to an artifacts tool server, and the reference builds only `action`, `url`, `prompt`, `page` and `version` for it (`chunk-ce30gv6s.js`, `chunk-qg1mcwy3.js`). Fixed: 37 surface rows added, and the completeness statement now says what was read and what was not.

## Boundary items

Items that this family leaves to another family, with the family that should own them:

- F02: the keybinding actions `voice:pushToTalk` (f02/R68) and `app:openArtifact` (f02/R69); the settings `agentPushNotifEnabled`, `inputNeededNotifEnabled` and `feedbackSurveyRate`.
- F03: the aliases `/rc`, `/remote`, `/tp`, `/share`, `/ios`, `/android` (kind `other`), and the not-available refusal of a hosted command (ADR 0038).
- F01: the records that hosted capabilities write (f01/R39, f01/R42) and the not-available line of a hidden option (f01/R9).
- F04: `forceLoginOrgUUID` (f04/R16), `gatewayInternalNetworks` and the sign-in through an organization's gateway (f04/R21), the plan and limit commands (f04/R43), the quota of a Provider account (f04/R52).
- F07: the memory behaviour of the hosted memory stores (f07/R45).
- F10: `plugin tag --remote`; the bundled skills `artifact-capabilities`, `artifact-diagramming`, `artifact-design` and `design-sync`.
- F11: `mcp add --web`, `mcp serve --session-tunnel`, `allowAllClaudeAiMcps`, `disableClaudeAiConnectors`, `ENABLE_CLAUDEAI_MCP_SERVERS`, `CLAUDE_CODE_MCP_CONNECTOR_PREWAIT_MS`, and the control subtypes that a remote host sends.
- F12: `/schedule`, `/daemon`, `CLAUDE_BG_GATEWAY_WITHHELD`, `CLAUDE_CODE_SPAWNED_BY_SERVER`, `CLAUDE_CODE_HOLD_REPORT_PARK_AT_INIT`.
- F13: `/desktop`, `/ide`, `/copy`, `/terminal-setup`, the `CLAUDE_CODE_HOST_*` names and `CLAUDE_ARTIFACT_HOST_GRANT`.
- No family yet: the fourteen variable names whose effect was not traced (research/surface.md, Completeness), to be settled with the items in no list after ticket 21.
