---
title: "F14 Hosted capabilities: remotely owned Sessions, hosted review, gateway and sharing, browser, mobile and voice, and the vendor's account services"
spec_id: f14-hosted-capabilities
status: approved
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:685f295212ab9b3778317be195471b554628c3b070cf6671695b1ba8c1cffd7a"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F14 Hosted capabilities: remotely owned Sessions, hosted review, gateway and sharing, browser, mobile and voice, and the vendor's account services

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F14: remotely owned Sessions (Remote Control, cloud Sessions, teleport and self-hosted environments), hosted review, the gateway, sharing (artifacts, projects, onboarding guides), the browser, mobile and voice capabilities, the tools of the vendor's hosted services, organizational policy and the vendor's account services, and the export of telemetry. Each capability is one requirement row with its reference evidence and its scope. Almost every row waits for Ryuzi's own server, web app and mobile app (`deferred: server and web-app phase`), or is withdrawn because it only serves the vendor's own service. The one `in` row, the export of OpenTelemetry data to the user's own collector, has its state in [ledger.md](ledger.md). Every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a user of a connected service, I can distinguish supported, unauthorized, quota-limited and unavailable operations." Its distinguishing observation: "Observe an authorized equivalent handle a non-sensitive request and a denial. Offline handling, menu visibility and fixture responses are not evidence of a working hosted service."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic". The owner's ruling of 2026-12-16 puts the hosted capabilities on the roadmap, through Ryuzi's own self-hosted web app and mobile app (product-parity/D19).

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cell of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register part.

## Goals, non-goals, anti-goals

- Goal: every F14 item the extraction method of the root spec returns is owned by one row here.
- Goal: an agent can tell from the scope of a row whether it waits for Ryuzi's own hosts, is withdrawn as the vendor's own service, or is built now.
- Non-goal: designing Ryuzi's server, web app or mobile app. Each gets its own design in the server and web-app phase (product-parity, Out of scope).
- Non-goal: closing a gap or measuring the reference again. No fixture records a hosted capability of this family.
- Anti-goal: a simulated hosted service. A row that waits for a host is not delivered by a menu entry, an offline refusal or a fixture response (the family's distinguishing observation).

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | Remote Control: a local Session, or a local machine through the hidden `remote-control` subcommand, is controlled from the vendor's web app or mobile app, turned on by `/remote-control`, `--remote-control`, the start-up setting or the bridge variables, and turned off by `disableRemoteControl` (product-parity/D17, ADR 0076). | chunk-sk23fbq3.js: ".command("remote-control",{hidden:!0}).alias("rc").description("Control local sessions fro"; chunk-w5hzhzjk.js: "remoteControlAtStartup:()=>M().optional().describe("Start Remote Control bridge" | deferred: server and web-app phase |
| **R2** | A cloud Session is created or attached from the terminal (`--cloud` and its deprecated alias `--remote`, `--environment` and its alias `--pool`, `--ref`, `--on-branch`, `--forward-home-settings`, `--correlation-id`, `--metadata`), with its default environment chosen by `/remote-env` and the `remote` setting (product-parity/D17, ADR 0076). | chunk-ht86dyvc.js: "("--cloud [description" | deferred: server and web-app phase |
| **R3** | A Session that runs as a cloud Session shows its address and QR code (`/session`), chooses whether the local plugins go with it (`/cloud-plugins`), and reads its runtime, worker, ingress and proxy variables from the vendor's environment (product-parity/D5, ADR 0076). | chunk-apeq4vjx.js: "type:"local-jsx",name:"session",aliases:["remote"],description:"Show cloud sessi"; chunk-gw03y702.js: "CCR_SESSION_PROFILE:()=>xi" | deferred: server and web-app phase |
| **R4** | `/teleport` and `--teleport` bring a cloud Session into the local terminal (product-parity/D17, ADR 0076). | chunk-apeq4vjx.js: "type:"local-jsx",name:"teleport",get description(){return"Resume a cloud session" | deferred: server and web-app phase |
| **R5** | `/web-setup` connects a GitHub account so that cloud Sessions can reach the user's repositories (product-parity/D17, ADR 0076). | chunk-hj4h3m2c.js: "type:"local-jsx",name:"web-setup",description:"Set up cloud sessions with your G" | deferred: server and web-app phase |
| **R6** | `autoUploadSessions` mirrors local Sessions to the vendor's web app as view-only (product-parity/D17, ADR 0076). | chunk-w5hzhzjk.js: "autoUploadSessions:()=>M().optional().describe("Mirror local sessions to claude" | deferred: server and web-app phase |
| **R7** | Self-hosted environments run cloud Sessions on the user's own runners: the runner process and its variables, and the nine `self_hosted_runner_*` tools that read, requeue, start and tail them (product-parity/D5, ADR 0076). | chunk-gv6z86c7.js: "searchHint:"read self-hosted environment aggregates and queue counts",backg" | deferred: server and web-app phase |
| **R8** | A cloud Session runs tools on this computer: `--attach-serve` binds a serve-only helper, and the `remoteTools` setting and the remote-tools variables decide what is served and whether unattended serving is allowed (product-parity/D5, ADR 0076). | chunk-ht86dyvc.js: "("--attach-serve <session_id>","Attach a serve-only helper to a bound cloud sess" | deferred: server and web-app phase |
| **R9** | `remoteMessageReceipts` sets the delivery notices of messages between this Session and cloud or Remote Control Sessions (product-parity/D5, ADR 0076). | chunk-w5hzhzjk.js: "remoteMessageReceipts:()=>B(["on","always","off"]).optional().catch(void 0).des" | deferred: server and web-app phase |
| **R10** | `/__remote-workflow` runs the workflow script that a server delivered to a server-launched Session, with its script and argument variables (product-parity/D5, ADR 0076). | chunk-apeq4vjx.js: "type:"local",name:"__remote-workflow",description:"Run the workflow script deliv" | deferred: server and web-app phase |
| **R11** | The ReadCloudSession tool reads a cloud Session's report, transcript and status (product-parity/D5, ADR 0076). | chunk-706v46py.js: "searchHint:"read a cloud session's report, transcript and status",whenToUse" | deferred: server and web-app phase |
| **R12** | Hosted triggers and inboxes: RemoteTrigger manages cloud routines and their runs, ReadNotifications reads queued external notifications, and FetchInboxMessage reads a relayed message from a linked thread (product-parity/D5, ADR 0076). | chunk-x036jae9.js: "searchHint:"manage cloud scheduled tasks (agent routines); inspect their ru" | deferred: server and web-app phase |
| **R13** | Hosted review: `/ultrareview` and the `ultrareview` subcommand run a cloud-hosted multi-agent review of a branch or pull request and print or post its findings (product-parity/D19, ADR 0076). | chunk-sk23fbq3.js: ".command("ultrareview [target]").usage("[target] [options]").description("Run a cloud-host" | deferred: server and web-app phase |
| **R14** | `/autofix-pr` monitors the current pull request and fixes its issues in a cloud Session (product-parity/D19, ADR 0076). | chunk-apeq4vjx.js: "type:"local-jsx",name:"autofix-pr",description:"Monitor and autofix any issues w" | deferred: server and web-app phase |
| **R15** | The `gateway` subcommand runs the enterprise authentication and telemetry gateway from a YAML configuration, or only checks the configuration with `--check` (product-parity/D19, ADR 0076). | chunk-sk23fbq3.js: ".command("gateway").description("Run the enterprise auth/telemetry gateway").requiredOptio" | deferred: server and web-app phase |
| **R16** | Artifacts: `/artifacts` browses the published and shared pages, `/design` and `/slides` make a new page from a brief, `--watch-artifact` follows a page's versions and comments, and the artifact settings and variables turn the feature and its parts on or off (product-parity/D19, ADR 0076). | chunk-apeq4vjx.js: "type:"local-jsx",name:"artifacts",aliases:[],description:"Browse your published" | deferred: server and web-app phase |
| **R17** | The artifact tools publish a page (Artifact), read and answer its comments (ArtifactComments), read and write its shared data (ArtifactData), check what its viewers saw (ArtifactCheck) and run its SDK code (AppifactRepl) (product-parity/D19, ADR 0076). | chunk-yx0ap946.js: "searchHint:"render an HTML file to a claude.ai web page",briefStandalone:!0" | deferred: server and web-app phase |
| **R18** | The project tools read and write the Session's attached hosted project (Projects) and send the Session to a new or existing hosted project (SendToProject, SendToProjectContext) (product-parity/D19, ADR 0076). | chunk-56zj0e8g.js: "searchHint:"send this session to a Claude Project (cloud)",shouldDefer:!0,b" | deferred: server and web-app phase |
| **R19** | The memory store tools list, read and write the documents of the account's hosted memory stores; the memory behaviour itself is f07/R45 (product-parity/D5, ADR 0076). | chunk-3xbbwbcr.js: "searchHint:"save a document to a memory store",shouldDefer:!1,backgrounding" | deferred: server and web-app phase |
| **R20** | Team onboarding: ShareOnboardingGuide uploads the onboarding guide and returns a team share link, and ShowOnboardingRolePicker shows the role picker (product-parity/D19, ADR 0076). | chunk-706v46py.js: "searchHint:"upload ONBOARDING.md and get a team share link",backgrounding:" | deferred: server and web-app phase |
| **R21** | The account's hosted plugins and skills: the plugins and skills enabled in the vendor's web app are synced unless the two sync settings turn them off, SuggestSkills and SuggestPluginInstall offer to add them, and PublishPlugin shares a plugin with the team or organization library (product-parity/D5, ADR 0076). | chunk-w5hzhzjk.js: "syncClaudeAiPlugins:()=>M().optional().describe("Set to false to turn off synci" | deferred: server and web-app phase |
| **R22** | The propose_skills tool proposes skills from recurring procedures for the user to review and save, in a remotely owned Session (product-parity/D5, ADR 0076). | chunk-5gpk7yzd.js: "searchHint:"propose skills from recurring procedures for the user to review" | deferred: server and web-app phase |
| **R23** | The connector directory tools list the account's installed connectors (ListConnectors), search the hosted registry (SearchMcpRegistry) and resolve a connector's details (SuggestConnectors); connecting a tool server is F11's (product-parity/D5, ADR 0076). | chunk-yy4gj6ra.js: "searchHint:"discover MCP connectors by keyword",backgrounding:"never",maxRe" | deferred: server and web-app phase |
| **R24** | The browser capability (Claude in Chrome): `/chrome` opens its settings, `--chrome` and `--no-chrome` turn it on or off, the bundled `/claude-in-chrome` skill drives the browser, OfferChromeSetup offers its set-up, the hidden `edit-chrome-settings` subcommand applies an editor host's edit, and its setting and variables set its permissions and pairing (product-parity/D19, ADR 0076). | chunk-apeq4vjx.js: "name:"chrome",description:"Open Claude in Chrome settings",availability:["claude" | deferred: server and web-app phase |
| **R25** | `/mobile` (aliases `/ios` and `/android`) shows a QR code to download the vendor's mobile app (product-parity/D19, ADR 0076). | chunk-apeq4vjx.js: "type:"local-jsx",name:"mobile",aliases:["ios","android"],description:"Show QR co" | deferred: server and web-app phase |
| **R26** | The PushNotification tool sends a notification to the user on the terminal and, optionally, to the mobile app; the notification settings are f02/R36 (product-parity/D19, ADR 0076). | chunk-wa3pvff1.js: "searchHint:"send a notification to the user via terminal and optionally mob" | deferred: server and web-app phase |
| **R27** | Voice input: `/voice` turns voice mode on, off, or to hold or tap, and the `voice` setting and the voice variables set its mode and its streaming service; the push-to-talk key is f02/R68 (product-parity/D19, ADR 0076). | chunk-apeq4vjx.js: "type:"local",name:"voice",description:"Toggle voice mode",argumentHint:"[hold" | deferred: server and web-app phase |
| **R28** | `/feedback` and `/bug` send feedback or a bug report with the Session to the vendor, unless the two variables turn the commands off (product-parity/D5, ADR 0076). | chunk-apeq4vjx.js: "type:"local-jsx",name:"feedback",description:"Send feedback to Anthropic or repo" | deferred: server and web-app phase |
| **R29** | The SendFeedback tool drafts a feedback report into a queue, with the notice that `feedbackDrafts` sets and the variable that turns it off (product-parity/D5, ADR 0076). | chunk-w5hzhzjk.js: "feedbackDrafts:()=>B(["notify","quiet","off"]).optional().describe('Model-draft" | deferred: server and web-app phase |
| **R30** | `allowedAdminConsoleOrgUUIDs` names the organizations whose admin console settings this computer takes at an organization sign-in, and refuses a sign-in to any other organization (product-parity/D10, product-parity/D22, ADR 0076). | chunk-w5hzhzjk.js: "allowedAdminConsoleOrgUUIDs:()=>ct([n(),P(n())]).optional().describe("@internal" | deferred: server and web-app phase |
| **R31** | `--file` downloads files from the vendor's file storage into the working directory at start-up (product-parity/D5, ADR 0076). | chunk-ht86dyvc.js: "("--file <specs...>","Files to download at startup. Format: file_id:relative_pat" | deferred: server and web-app phase |
| **R32** | OpenTelemetry export: when telemetry is turned on, metrics, logs and traces go to the user's own collector, with the exporters, endpoints, protocols, headers (and the headers helper), certificates, retries, intervals, limits and content switches that the `OTEL_*` variables and `otelHeadersHelper` set, and each try of a request is an event of its own on the span of the request. | chunk-w5hzhzjk.js: "otelHeadersHelper:()=>n().optional().describe("Path to a script that outputs Op"; changelog 2.1.349: "each try now has its own event, so add up every event" | in |
| **R33** | `/privacy-settings` shows and updates the privacy settings of the vendor's account. | chunk-apeq4vjx.js: "type:"local-jsx",name:"privacy-settings",description:"View and update your priva" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R34** | `/passes` shares a free week of the vendor's product with friends and earns usage credits. | chunk-apeq4vjx.js: "type:"local-jsx",name:"passes",get description(){if(ean())return"Share a free we" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R35** | `/install-github-app` sets up the vendor's GitHub Actions for a repository, unless its variable turns it off, and `/install-slack-app` installs the vendor's Slack app. | chunk-apeq4vjx.js: "type:"local-jsx",name:"install-github-app",description:"Set up Claude GitHub Act" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R36** | The vendor's design product: `/design-login`, `/design-consent` and `/design-revoke` authorize or revoke access to its design projects. | chunk-apeq4vjx.js: "type:"local-jsx",name:"design-login",description:"Authorize design-system access"; changelog 2.1.349: "Removed `/design-login`, `/design consent` and `/design revoke`" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R37** | `/stickers` and `/radio`, which point at the vendor's sticker offer and its radio stream. | chunk-apeq4vjx.js: "Yvt({name:"radio",description:"Listen to Claude FM lo-fi radio"}),...s5?[s5]:[]," | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R38** | The vendor's own telemetry and error reporting (its event logging, its metrics and log services, its internal OpenTelemetry endpoints and their switches), which report to the vendor and not to the user. | chunk-gw03y702.js: "DISABLE_ERROR_REPORTING:()=>YO" | Withdrawn (2026-12-18: not-copied: identity, product-parity/D1) |
| **R39** | The vendor's account programs: `/access` shows the verification programs the account is in, and `/use-case` chooses the account's Life Sciences use case. | chunk-apeq4vjx.js: "name:"access",description:"View the verification programs your account is in"" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R40** | `/ultraplan` drafts an editable plan in a cloud Session, with the prompt file that `ULTRAPLAN_PROMPT_FILE` names (product-parity/D17, ADR 0076). | chunk-apeq4vjx.js: "type:"local-jsx",name:"ultraplan",get description(){return" | deferred: server and web-app phase |
| **R41** | The design product's tools: the hidden `design-login` subcommand and its options authorize access from a script, the ClaudeDesign and DesignSync tools work with the account's design projects, and the design variables set the sign-in client and turn the sync on (product-parity/D19, ADR 0076). | chunk-gy5ybzep.js: "searchHint:"work with Claude Design (claude.ai/design) projects",background" | deferred: server and web-app phase |
| **R42** | The vendor's feature-flag service and its local overrides: the flag service's address, refresh and kick variables, `DISABLE_GROWTHBOOK`, and the codename variables `CLAUDE_CODE_<ADJECTIVE>_<NOUN>` that each force one flag, which switch only features the vendor's flag service controls (ADR 0076). | chunk-gw03y702.js: "CLAUDE_CODE_AMBER_ASTROLABE:()=>Vs" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R43** | Usage attribution to the vendor's claude.ai Projects: `/project`, `--workload`, `attributionProject`, `attributionProjectPolicy` and the attribution variables, which report usage to the vendor's organization accounts. | chunk-ht86dyvc.js: "new wi("--workload <tag>","Workload tag for billing-header attribution (cc_workload). Process-scope" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |

Acceptance examples:

- R1: Given Ryuzi before its own server exists, when `--remote-control` is given, then Ryuzi refuses it with the check message of f01/R9 or ADR 0022's not-available line, sends nothing and does not claim the capability; the row stays `deferred`.
- R13: Given `/ultrareview` typed in full, when it runs, then Ryuzi shows `/ultrareview is not available in Ryuzi.` (ADR 0038, f03's refusal) and no review is started anywhere.
- R32: Given `CLAUDE_CODE_ENABLE_TELEMETRY=1`, `OTEL_METRICS_EXPORTER=otlp` and `OTEL_EXPORTER_OTLP_ENDPOINT` set to a local collector, when a print run ends, then the collector has received the metrics the reference sends in the same run, with Ryuzi's own names where the reference names its product.

Notes on the rows:

- The refusal that Ryuzi shows today for a hosted command or option is not this family's: the not-available line of a slash command is F03's (ADR 0038), and that of a hidden option is f01/R9 (ADR 0022). The rows here own the capability the command or option opens.
- The aliases of the commands here (`/rc`, `/remote`, `/tp`, `/share`, `/ios`, `/android`) are F03 items of kind `other`.
- The records that hosted and remote capabilities write (`system/bridge_state`, `cloud_session_status`, `feedback_draft_queued`, `voice_call_talk` and the others) are f01/R39, and `keep_alive` is f01/R42.
- The control subtypes that a remote host or the vendor's services send are F11's.
- The sign-in through an organization's gateway is f04/R21, the forced login organization f04/R16, and the vendor's plan and limit commands f04/R43. The connector settings `allowAllClaudeAiMcps` and `disableClaudeAiConnectors`, and `mcp add --web`, are F11's.

## Current state

The survey of 2026-12-17 traced 12 hosted capabilities for this family (notes in the run's research folder of the main checkout, `ref-f11-f13-f14.md` and its detail file). For F14:

- Ryuzi has none of the hosted capabilities. The owner's rulings of 2026-12-16 put them on the roadmap, through Ryuzi's own hosts (product-parity/D17, D18, D19).
- A hidden option that serves a hosted service is refused with `Error: <option> is not available in Ryuzi.` (`apps/cli/src/adapters/input/cli/hidden.rs`, ADR 0022). A listed hosted command (`/feedback`, `/mobile`, `/radio`) stays listed, and the off-for-setup names (`/artifacts`, `/remote-control`, `/teleport`, `/ultrareview`, `/voice`, `/web-setup` and the others ADR 0038 lists) are never listed; running either gives `/<name> is not available in Ryuzi.` (`crates/ryuzi-engine/src/domain/command.rs`, `apps/cli/src/adapters/input/tui/composer/enter_run_menu.rs`).
- Ryuzi exports no OpenTelemetry data. Its git probe removes the `OTEL_*` and `ANT_OTEL_*` variables before git starts (`crates/ryuzi-engine/src/adapters/output/git/local/probe.rs`).
- The quota of each Provider account, which the old plan listed with this family, is f04/R52 (ADR 0060).
- The verbatim register part of this family is [research/register.md](research/register.md). The old interaction contract has no part for this family.

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- A `deferred` row of this family names the root decision it waits on in its capability text: product-parity/D5 (a host or the vendor's services), D10 (organizational policy), D17 (remotely owned Sessions) or D19 (browser, mobile, voice, hosted review, gateway and sharing).

## Approaches considered

1. **One row per hosted capability, with its commands, options, settings, variables and tools grouped under it (chosen).** A host that Ryuzi builds later delivers a capability whole, and each group can be ticketed as one piece. The surface list still names every item.
2. One row per item. Rejected: about 490 items, most of them variables of a cloud Session or a self-hosted runner, would give rows that differ only in a name.
3. Every vendor-hosted item withdrawn as `not-copied`. Rejected: the root spec defers a capability that a later Ryuzi server or web app can serve (product-parity R4, D5, D19); only the vendor's own services are withdrawn.

## Design

### Ownership in this family

- F14 takes the items whose behaviour is a remotely owned Session, hosted review, the gateway, sharing, the browser, mobile or voice capability, the vendor's account services, or the export of telemetry (D1, D7).
- The tools of the vendor's hosted services are F14's: memory stores, design, projects, artifacts, cloud Sessions, triggers, inbox, self-hosted runners, connector and plugin registries, onboarding, browser set-up and feedback, with PushNotification and propose_skills, which the reference turns on only in a remotely owned Session or a vendor-hosted environment (the orchestrator's ruling of 2026-12-18; f08 D6).
- The options of a subcommand of this family are written `<subcommand path> <flag>` (product-parity/D45). The root options here are those whose effect is a hosted capability.
- A variable or setting that a host program sets for its own launch (`CLAUDE_CODE_HOST_*`, `CLAUDE_ARTIFACT_HOST_GRANT`) is F13's, which comes first in family order (product-parity/D24). A variable of a cloud Session's runtime is F14's.
- The not-available refusals (F03, f01/R9), the records (F01), the control subtypes (F11), the keybinding actions (F02) and the connector settings of the tool server client (F11) are cited, not listed.
- Each scope follows the root spec: a capability that Ryuzi's own server, web app or mobile app can serve is `deferred: server and web-app phase` (product-parity R4); a command that only serves the vendor's own service is withdrawn as `vendor-hosted` under ADR 0038, which covers commands only (D3, D9); the vendor's own telemetry is withdrawn as `identity` (D4); a command behind a flag of the vendor's service is not withdrawn under product-parity/D46, because that service can turn the flag on for some accounts (D5).

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F14 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- Until a `deferred` row is delivered by Ryuzi's own host, the command or option that opens it gives Ryuzi's not-available line and sends no request (ADR 0022, ADR 0038). That line is not a delivery of the row.
- A capability that needs a real account or backend is never shown as working with a placeholder (product-parity, "External capabilities must be real").
- With telemetry off, Ryuzi sends no OpenTelemetry data and opens no connection to a collector (R32).
- A withdrawn row keeps its id, so that a later ruling can bring it back with the same id.

## Testing decisions

- R32 is observed at AS1 of the root spec: a print run with the telemetry variables set, against a local OpenTelemetry collector that records what it receives, compared with the same run of the reference.
- The `deferred` rows have no test until their host's design exists (product-parity/D18). The refusal that Ryuzi shows today is tested by F03 and F01.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 38 of the docs-restructure-parity-audit plan then cuts the family's tickets: one work ticket for R32 and one `draft` story for the `deferred` rows, and fills the ticket cell of the ledger. Backing out: nothing outside this folder depends on it before ticket 38.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The export of telemetry to the user's own OpenTelemetry collector belongs to F14, as an account and organization service that no other family's subject names; the survey of 2026-12-17 placed it here | F14; F15; F02 | F14 | agent's call |
| D2 | OpenTelemetry export (R32) is `in`, because it needs no vendor service: the user's own collector receives the data, and a user or script turns it on locally | in; deferred | in | agent's call |
| D3 | The commands of the vendor's own account services with no counterpart a Ryuzi host could serve (privacy settings, passes, the GitHub and Slack apps, the design product's sign-in, stickers and radio, the account programs) are withdrawn as `vendor-hosted` under ADR 0038, as f04/R43 does for the plan commands. ADR 0038 covers commands only: a visible or hidden built-in command that serves the vendor's hosted service is reported unavailable. The variable that only turns a withdrawn command off goes with it, as f04/R43's does | withdrawn; deferred | withdrawn | agent's call (R10 verification, 2026-12-18) |
| D4 | The vendor's own telemetry and error reporting (R38) is withdrawn as `identity` under product-parity/D1: it reports to the vendor, which Ryuzi never does under its own identity | withdrawn as identity; vendor-hosted | identity | agent's call |
| D5 | `/access`, `/use-case` and `/ultraplan` are not withdrawn under product-parity/D46: each `isEnabled` reads a flag of the vendor's service (`tengu_rustling_rainbow`, `tengu_federated_possum`, `tengu_ultraplan_config`), which that service can turn on for some accounts, so the reference does not disable them for every user (no local override: this build's flag client returns no environment or configuration overrides). `/access` and `/use-case` serve only the vendor's account and are withdrawn with D3 (R39); `/ultraplan` drafts a plan in a cloud Session and is deferred with the cloud Sessions (R40) | R39 and R40; every one under D46 | R39 and R40 | agent's call (R10 verification, 2026-12-18) |
| D6 | Feedback to the vendor (R28, R29) is `deferred`, like the session quality survey (f02/R39), because Ryuzi's own server can receive reports | deferred; withdrawn | deferred | agent's call |
| D7 | The bundled commands `/design`, `/slides` and `/claude-in-chrome`, which serve artifacts and the browser, are listed here and not with the bundled skills of F10 | F14; F10 | F14 | agent's call |
| D8 | The env-var items of F14 are the names whose prefix or name names a cloud Session, Remote Control or its bridge, a self-hosted runner, hosted review, the gateway, artifacts, the design product, the browser, voice, feedback or telemetry; the host-program names that F13 lists, the names of other families' drafts and fourteen names whose effect was not traced are left out (research/surface.md, Completeness) | this filter; every name read one by one | this filter | agent's call |
| D9 | The non-command items of the design product (the hidden `design-login` subcommand and its options, the ClaudeDesign and DesignSync tools and the design variables) are deferred in R41 and not withdrawn with R36, because ADR 0038 covers commands only and no other ADR withdraws them; like every other tool of the vendor's hosted services here, they wait for Ryuzi's own hosts (product-parity/D19) | deferred; withdrawn with R36 | deferred | agent's call (R10 verification, 2026-12-18) |
| D10 | R42 cites ADR 0076 in place of product-parity/D46. D46 covers an item that the reference registers but disables for everyone, and D5 above rules that a flag of the vendor's service is not such a disabling. The flag service is one of the vendor's hosted services, which ADR 0076 does not copy, and its Consequences name `not-copied: not applicable` as the scope of such a row. The scope cell still cites product-parity/D23, and that basis is in doubt: a codename variable that is set replaces the flag's value (chunk-8mwebe6s.js: "function FE(e,o,a,s){if(s!==void 0)return s;"), so a user who sets one sees the feature behind the flag change. A trace of the feature that each codename variable switches settles it: a variable whose feature a family builds moves to that family's row, and only the rest stay here | ADR 0076; product-parity/D46; no citation besides D23 | ADR 0076 | agent's call |
| D11 | Each `deferred: server and web-app phase` row cites ADR 0076 beside the root decision it waits on, because that ADR records why these capabilities wait for Ryuzi's own hosts | cite it; the root decision alone | cite it | agent's call |
| D12 | R32 follows what the changelog of 2.1.345 to 2.1.354 says about events, spans, switches and retries (product-parity/D50). R36 cites the entry that removes its commands, and stays withdrawn. The other entries of the family concern deferred rows, whose host spec reads them again when it is written | change R32; keep the row of 2.1.337 | change R32 | agent's call |
| D13 | `CLAUDE_CODE_PROPAGATE_TRACEPARENT` moves from R38 to R32: it puts the user's own trace on a Provider request and reports nothing to the vendor. The `OTEL_*` names that the survey missed join R32, because their effect is seen at the user's collector | move and add them; leave them out as names of a library | move and add them | agent's call |

## Left to the builder

- The wording of the gap in `ledger.md`.
- How the family's tickets group the rows (ticket 38).

## Out of scope

- The design of Ryuzi's own server, web app, desktop app, editor extension and mobile app (product-parity, Out of scope).
- Handing a Session to an editor or desktop host: F13.
- The quota and usage of a Provider account: F04 (f04/R41, f04/R52).
- The not-available refusals of hosted commands and options: F03 and f01/R9.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0016](../../adr/0016-no-remote-managed-settings-or-policy-requests.md), [0022](../../adr/0022-substitute-hosted-service-spans-in-hidden-option-messages.md), [0038](../../adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), [0060](../../adr/0060-show-subscription-quota-and-reset-credits-in-usage.md), [0076](../../adr/0076-wait-for-ryuzis-own-hosts-for-capabilities-that-need-a-host-or-the-vendors-services.md)
