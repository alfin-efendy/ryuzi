---
title: "F09 Settings and policy: settings sources and precedence, settings errors, permission rules, managed policy, workspace trust and added directories"
spec_id: f09-settings-and-policy
status: approved
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:a9350fa84e2145467df0f41c1cf276b673ac8cda76a8299b5086acc9ffebf9a0"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F09 Settings and policy: settings sources and precedence, settings errors, permission rules, managed policy, workspace trust and added directories

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F09: the settings files, their sources and their precedence, the handling of an invalid settings file, the permission rules and the panel that edits them, managed policy, workspace trust and added directories. Each capability is one requirement row with its reference evidence and its scope. The state of each row (delivered, partial, measured or unmeasured) and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a user or administrator, I can tell which setting or policy applied and why." Its distinguishing observation: "Test conflicting sources in two workspaces, an invalid file and a restricted operation. A project preference cannot silently broaden authority."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register part.

## Goals, non-goals, anti-goals

- Goal: every F09 item that the extraction method of the root spec returns is owned by one row here.
- Goal: a user or an administrator can tell from the ledger which source, rule and trust behaviours Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the behaviour behind a setting key of another family. The `model` key is F04's, `permissions.defaultMode` is F08's and `hooks` is F10's; this family owns only how their sources combine (R3).
- Anti-goal: a project file that grants itself more authority than the reference lets it have. Where Ryuzi withholds more than the reference (ADR 0006, ADR 0052), the row says so with `Deviates:`.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | The user settings file in the profile folder, and the project and local settings files in the workspace, are the three file sources; a `settings.json` directly in the home folder is not read. | chunk-3j5m6x2e.js: "ps=["userSettings","projectSettings","localSettings","flagSettings","policySettings"]"; research/register.md, the user settings row of wave 7 | in; Deviates: ADR 0005 |
| **R2** | `CLAUDE_CONFIG_DIR` names the profile folder that holds the user settings file and the global state file; unset, they are in `.claude` under the home folder and `.claude.json` beside it, an empty value is refused, and a value that starts with `~` is not expanded and is warned about. | chunk-008htpm2.js: "CLAUDE_CONFIG_DIR is set but empty. Unset it or set it to a folder"; chunk-gw03y702.js: "CLAUDE_CONFIG_DIR:()=>uI"; changelog 2.1.352: "Added a warning at startup when `CLAUDE_CONFIG_DIR` starts with `~`" | in; Deviates: ADR 0004 |
| **R3** | A key set in several sources takes the later source's value (user, project, local, the `--settings` source, then managed policy), permission rule arrays are unions, and nested objects such as `hooks` merge. `disableAllHooks`, `disableSkillShellExecution` and `"skipWebFetchPreflight": false` of the user file win over the project file, but not over the local file. | chunk-3j5m6x2e.js: "ps=["userSettings","projectSettings","localSettings","flagSettings","policySettings"]"; research/register.md, the merging row of waves 3 and 4; changelog 2.1.353: "in user settings to win over a project's `.claude/settings.json`, but not over `settings.local.json`" | in |
| **R4** | `env` sets environment variables for the Session, merged per variable across sources with the later source winning, and replaces the process value of the same variable. A numeric variable takes a unit such as `64k`, and a duration such as `60s` is ignored. | chunk-w5hzhzjk.js: ",env:()=>fe(()=>byl()).describe("Environment variables to set for Claude Code"; changelog 2.1.339: "`64k` now means 64000, and durations like `60s` are ignored" | in |
| **R5** | `--settings <file-or-json>` loads more settings from a file or an inline JSON string, which win over the three files; an inline value in braces that is no JSON stops the run with an exact stderr line, exit 1 and no request, and any other value is a file path. | chunk-ht86dyvc.js: ".option("--settings <file-or-json>","Settings file or JSON string to load" | in |
| **R6** | `--setting-sources <sources>` loads only the listed user, project and local sources, never filters `--settings`, and refuses an unknown source with exit 1 and no request. | chunk-ht86dyvc.js: ".option("--setting-sources <sources>","Comma-separated list of setting sources to load" | in |
| **R7** | `--safe-mode` and `CLAUDE_CODE_SAFE_MODE` start a Session with every customization source turned off, while managed settings still apply. | chunk-ht86dyvc.js: ".option("--safe-mode","Start with all customizations (CLAUDE.md, skills," | in |
| **R8** | `--restricted` and `CLAUDE_CODE_RESTRICTED` remove the code-running tools unless `--tools` names them and ignore the user, project and local settings files, while managed settings and `--settings` still apply. The file tools stay inside the working directories, bypassPermissions is refused, no plugin language server starts, and no rule or hook approves a write to settings, git and tool-configuration files. | chunk-ht86dyvc.js: ".option("--restricted","Restricted mode: removes the built-in tools that run"; chunk-ht86dyvc.js: "starts no plugin language servers, confines the file tools to the working directories" | in |
| **R9** | A settings file with a syntax error or a value the schema refuses is skipped whole, its `env` included, and the other sources still apply; a permission rule or hook event that is refused removes only that entry; an unknown top-level key and `$schema` are not errors. | chunk-jweyq8hm.js: "These settings did not load, so nothing in them is in effect,"; chunk-w5hzhzjk.js: "return{$schema:()=>n().optional().describe("JSON Schema reference for Claude Code" | in |
| **R10** | In print mode a skipped file writes the recorded notice on stderr, with one line for each problem that names the file, and the run goes on with exit 0; with `--output-format json` stderr stays empty. | chunk-jweyq8hm.js: "These settings did not load, so nothing in them is in effect," | in |
| **R11** | Each problem line names the key path and the schema's message, such as `Invalid or malformed JSON` (the dialog adds the line and column), `Expected string, but received number` or `Invalid value. Expected one of: "disable"`. | chunk-2bzq81y4.js: "l="Invalid or malformed JSON";else l='Expected ${s.expected}," | in |
| **R12** | Interactively a skipped file opens the Settings Error dialog with Fix, Exit and Continue (and their digits); Exit and Esc exit 1, Continue opens the composer without the file, and Fix submits a prompt naming the file; in an untrusted workspace the trust dialog comes first. | chunk-pvzsm34x.js: "const k=t?"Settings Error":"Settings Warning",S=t?d:n;let"; chunk-pvzsm34x.js: "{label:"Exit and fix manually",value:"exit"},{label:"Continue without these" | in |
| **R13** | A writer of a settings file rewrites it once as two-space JSON with a final LF, puts its keys and its nested objects in the schema's order, and warns about a member that does not load. | chunk-w5hzhzjk.js: "return{$schema:()=>n().optional().describe("JSON Schema reference for Claude Code"; research/register.md, the key order row of wave 9 | in |
| **R14** | When a valid, untracked local settings file loads in a trusted repository, the first submission or print run appends `**/.claude/settings.local.json` to the user's git excludes file; a tracked or invalid local file, and an untrusted workspace, write nothing. | chunk-3ttvc3vm.js: "return ct(rn(),".config","git","ignore")}async function" | in; Deviates: ADR 0045 |
| **R15** | `permissions.allow`, `permissions.ask` and `permissions.deny` from every source decide a tool call: deny beats ask and ask beats allow in both directions, and in print mode an ask rule denies the call with the recorded message. | chunk-w5hzhzjk.js: "{allow:P(xi()).optional().describe("List of permission rules for allowed"; chunk-jr8btpsj.js: "Claude requested permissions to use" | in; Deviates: ADR 0064 |
| **R16** | Bash rules match as the reference matches them: `:*` and ` *` prefixes, wildcards in any position, compound commands whose every part must be allowed, pipes, and `$( )`, which rules never allow; an allow rule for a command does not cover it when `xargs` runs it. | chunk-w5hzhzjk.js: "error:"Prefix cannot be empty before :*",suggestion:"Specify a command prefix"; changelog 2.1.347: "to no longer cover those commands when `xargs` runs them" | in |
| **R17** | File-tool rules match as the reference matches them: Read and Edit path forms (`//d/`, `~/`, `/src/**`, `**/*.txt`), Edit rules deciding Write and NotebookEdit, Read rules deciding Glob and Grep, and read-denied folders left out of search results. | chunk-nrth4at7.js: "cCo="File is in a directory that is denied by your permission settings."" | in |
| **R18** | WebFetch rules match by `domain:`, with the recorded wildcard forms and trailing dot; a dotless host is refused after the rule check, and an `http://` URL is checked by its host. | chunk-1p5983y6.js: "function u_(e,o){if(!e.startsWith("domain:")" | in |
| **R19** | `--allowedTools` and `--disallowedTools` (with their `--allowed-tools` and `--disallowed-tools` aliases) add command-line rules: a disallowed tool is removed, a settings deny beats a command-line allow, and an ask rule still asks. | chunk-ht86dyvc.js: ".option("--allowedTools, --allowed-tools <tools...>",'Comma or"; chunk-ht86dyvc.js: ".option("--disallowedTools, --disallowed-tools <tools...>",'Comma or" | in |
| **R20** | A malformed rule is refused with the recorded message and suggestion, and a rule that can never match is named at interactive start-up with the rule to use instead, as is an allow rule that is wider than it looks; the Model is told when a rule that it saves never matches. | chunk-w5hzhzjk.js: "error:"Tool names must start with uppercase",suggestion:"; chunk-cw4tx8gp.js: "rule ${xn(u.ruleValue)} never matches${f===io?"":"; changelog 2.1.354: "Claude not being told when a rule it saves" | in |
| **R21** | A message that asks for permission names the allow rule the user can add to the local settings file, unless the variable of f02/R30 (`CLAUDE_CODE_HIDE_SETTINGS_HINT`) hides it. | chunk-zd8df33b.js: "to .claude/settings.local.json to let it run without"; chunk-gw03y702.js: "CLAUDE_CODE_HIDE_SETTINGS_HINT:()=>up" | in |
| **R22** | A lasting choice at a permission prompt saves its rule to the local settings file in the recorded words (a two-word command's first two words, a folder rule, a WebFetch domain), and a local file of another shape is handled as recorded. | chunk-zd8df33b.js: "to .claude/settings.local.json to let it run without"; research/register.md, the WebFetch and Read prompts row of wave 8 | in |
| **R23** | `/permissions` (alias `/allowed-tools`) opens on Allow beside Ask, Deny, Workspace and Recently blocked, lists the rules of every source sorted by their text, and offers search and tab navigation. | chunk-apeq4vjx.js: "e:"local-jsx",name:"permissions",aliases:["allowed-tools"],description:"Manage allow and" | in |
| **R24** | Adding a rule in the panel asks where to save it (local, project or user file, also by digit), writes only that file once and confirms it; deleting a rule names its source, and deleting a command-line or session rule writes no file. | chunk-tghfrfc6.js: ""Where should this rule be saved?":"Where should these"; research/register.md, the `/permissions` rows of waves 8 and 9 | in |
| **R25** | An allow rule added under a matching deny or ask rule is saved with the recorded blocked or shadowed warning, and a save that fails warns on leaving the panel while the rule applies for the Session. | chunk-jr8btpsj.js: "Couldn't save this change to ${A.join(" and ")}, so it may stop" | in |
| **R26** | The Recently blocked tab lists the actions that auto mode's check refused; it waits for auto mode, the first item of the server and web-app phase (product-parity/D21). | chunk-tghfrfc6.js: "children:"No recent blocks. Commands auto mode blocks will appear here."" | deferred: server and web-app phase |
| **R27** | File-based managed settings (`managed-settings.json` and the `managed-settings.d` drop-in folder in the platform's system folder, and the HKLM and HKCU policy keys) form the highest-priority source. The system folder is the only source of the file tier: the pinned build ignores `CLAUDE_CODE_MANAGED_SETTINGS_PATH` (product-parity/D35). | chunk-2bzq81y4.js: "plist:"the managed preferences plist",hklm:"the HKLM policy"; chunk-008htpm2.js: "let r=d(n,"managed-settings.d"),a=await w(r,{withFileTypes:!0}).catch(e);if(typeof" | in |
| **R28** | `managedSourcesBehavior` and `parentSettingsBehavior` decide how managed sources and the parent tier of `--managed-settings` and `--managed-settings-in-initialize` compose, and `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION` stops the union of the admin tier's `env`. | chunk-w5hzhzjk.js: ",managedSourcesBehavior:()=>B(["first-wins","merge"]).optional().describe('Controls how"; chunk-ht86dyvc.js: "new wi("--managed-settings <json>","Policy-tier settings JSON from a spawning" | in |
| **R29** | `policyHelper` and `policyHelpers` run an executable that computes managed settings at start-up, honoured only from an administrator's source. | chunk-w5hzhzjk.js: ",policyHelpers:()=>a(Rp().optional()).describe(" | in |
| **R30** | `allowManagedPermissionRulesOnly`, `allowManagedHooksOnly`, `allowManagedMcpServersOnly` and `strictPluginOnlyCustomization` in managed settings lock their surface to managed sources. | chunk-w5hzhzjk.js: ",allowManagedPermissionRulesOnly:()=>M().optional().describe("When true (and set in" | in |
| **R31** | Server-managed settings fetched from the vendor, with `forceRemoteSettingsRefresh` and the remote-settings variables. | chunk-9efjdcex.js: "Remote settings: Using override file ${f} (CLAUDE_CODE_REMOTE_SETTINGS_PATH), skipping API fetch" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0016) |
| **R32** | `wslInheritsWindowsSettings` lets WSL read the Windows policy chain; it has no effect on native Windows (product-parity/D16). | chunk-w5hzhzjk.js: ",wslInheritsWindowsSettings:()=>M().optional().describe("When set to true in either" | deferred: further platforms phase |
| **R33** | An interactive launch in an untrusted folder shows the trust dialog, which names the folder or the repository and gives one warning, before any request; Yes records `hasTrustDialogAccepted`, and No or Esc exits with the recorded message and records nothing. | chunk-8znqvxxq.js: "Claude Code didn't start because this folder isn't trusted."; chunk-48dbct1s.js: "disabledMcpjsonServers:[],hasTrustDialogAccepted:!1,hasClaudeMdExternalIncludesApproved:!1"; changelog 2.1.353: "to show only the folder or repository being trusted, one warning" | in; Deviates: ADR 0023 |
| **R34** | Trust covers child folders, a repository subfolder is decided by the repository root's entry, the home folder's Yes lasts for the Session only, and a sibling folder gets no grant, in the shell and in print mode. | chunk-8znqvxxq.js: "ge="Yes, I trust this folder and its repository";function"; chunk-8znqvxxq.js: "This is your home folder, so Yes lasts for this session only." | in |
| **R35** | Two launches that grant trust at the same moment both keep their entries: each write holds the lock beside the state file and renames a temporary file over it, waiting as `CLAUDE_CODE_CONFIG_LOCK_WAIT_MS` allows. | chunk-48dbct1s.js: "t("Lock acquisition took longer than expected - another Claude instance may be"; chunk-gw03y702.js: "CLAUDE_CODE_CONFIG_LOCK_WAIT_MS:()=>Up" | in |
| **R36** | A print run in an untrusted workspace drops the project's allow rules and added directories with one stderr notice per kind naming the trust remedy, and still applies its deny and ask rules. | chunk-hsgr4623.js: "this workspace has not been trusted. Run Claude Code interactively here once" | in |
| **R37** | A print run in an untrusted workspace applies the project's other values, except those that change a request's destination or credentials, which Ryuzi withholds. | chunk-hsgr4623.js: "this workspace has not been trusted. Run Claude Code interactively here once"; research/register.md, the project values before trust row | in; Deviates: ADR 0006 |
| **R38** | A print run in an untrusted workspace runs none of the project's or local file's hooks and starts none of its `.mcp.json` servers, with one notice per file; interactively nothing runs before the trust answer. | chunk-8znqvxxq.js: "This folder configures hooks that can run commands without asking, declared in"; research/register.md, the hooks and `.mcp.json` row of wave 9 | in; Deviates: ADR 0052 |
| **R39** | A local settings file that git tracks counts as project settings in an untrusted repository: its grants are dropped with the notice, and the profile records `localSettingsSeenGitTracked`. | chunk-hsgr4623.js: "return _e().projects?.[zGe()]?.localSettingsSeenGitTracked===!0}function W(e){let" | in |
| **R40** | `--ignore-persisted-trust` and `CLAUDE_CODE_IGNORE_PERSISTED_TRUST` make a host's launch honour no trust record; they serve an editor host (product-parity/D17). | chunk-3ttvc3vm.js: "var FDi="--ignore-persisted-trust";function HDi(){return" | deferred: server and web-app phase |
| **R41** | The hidden `workspace-trust` and `edit-permission-rules` subcommands report trust and apply a rule edit as JSON for the editor extension; they serve an editor host (product-parity/D17). | chunk-sk23fbq3.js: "o.command("workspace-trust",{hidden:!0}).allowExcessArguments(!1).description("Report"; chunk-gj0z18zb.js: "s.command("edit-permission-rules",{hidden:!0}).allowExcessArguments(!1).description("Apply" | deferred: server and web-app phase |
| **R42** | `--add-dir` and `permissions.additionalDirectories` add working directories that add up across sources, in absolute, `~/` and `../` forms, ignoring missing ones; interactively `--add-dir` asks at start-up, and No starts without it with the recorded notice. | chunk-ht86dyvc.js: ".option("--add-dir <directories...>","More directories Claude can access").addOption(new"; chunk-w5hzhzjk.js: ",additionalDirectories:P(n()).optional().describe("Additional directories to include in" | in |
| **R43** | `/add-dir` asks the trust question and then offers this Session, remembering in the local file, or no (also by digit), refuses a missing path, a file and the workspace itself, completes paths, and in print mode is refused as unavailable. | chunk-apeq4vjx.js: "e:"local-jsx",name:"add-dir",description:"Add a working"; chunk-wzsfm6gq.js: "r?"Adding a new directory:":"Moving to a" | in |
| **R44** | The Workspace tab of `/permissions` adds a directory for the Session after the trust question, removes one without changing a file, and refuses an empty path with the recorded message. | chunk-3q0hzbrw.js: "case"emptyPath":return"Give a directory path.";" | in |
| **R45** | `permissions.blockReadsOutsideWorkingDirectories` and `permissions.blockWritesOutsideWorkingDirectories` refuse file-tool reads or writes outside the working directories in every permission mode, and no allow rule lifts them. The reads key also asks about a shell command that names a path outside, in every mode, and the writes key also refuses writes to settings files and takes the worktree tools away. | chunk-w5hzhzjk.js: ",blockReadsOutsideWorkingDirectories:M().optional().describe('Refuse file-tool reads"; chunk-w5hzhzjk.js: "Also binds shell commands: one that names a path outside them is asked" | in |
| **R46** | The launcher-only working-directory keys and `--project-config-root` let a host program fix the working directories and the project configuration root; they serve a host (product-parity/D17). | chunk-ht86dyvc.js: "new wi("--project-config-root <dir>","Read project settings, .mcp.json and the"; chunk-w5hzhzjk.js: ",workingDirectoriesAsGiven:P(n().catch("")).optional().catch(void 0).describe("For the" | deferred: server and web-app phase |
| **R47** | `/config` opens the settings list with its search and toggles, and `/config key=value` (alias `/settings`) sets a setting by key, also in print mode. | chunk-apeq4vjx.js: "e:"local-jsx",name:"config",description:"Open"; chunk-apeq4vjx.js: "onInteractive:!0,description:"Set a setting by key",argumentHint:"key=value",isEnabled:()=>pe(),get" | in |
| **R48** | Internal switches of settings loading that change no behaviour a user or a script can observe: a configuration probe, watch events, the start-up work gate, late policy loading and a stop on an unusable profile. | chunk-gw03y702.js: "CLAUDE_CODE_CONFIG_PROBE:()=>Rp" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R49** | A deny or ask rule in a settings file may name one parameter of a tool server's tool, such as `mcp__github__create_pull_request(repo:acme*)`, and decides only the calls whose parameter matches. | changelog 2.1.352: "deny and ask rules on one parameter of an MCP tool" | in |
| **R50** | A global state file that is damaged ends a print run with a text that names it. With `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP` the run restores the newest good backup and goes on. | changelog 2.1.348: "restores a damaged `~/.claude.json` from its newest good backup instead of exiting" | in |
| **R51** | Before the Model uses a worktree of another repository that the user has not trusted, such as a submodule, a person is asked. | changelog 2.1.341: "a worktree of another repository, such as a submodule, that you haven't trusted" | in |
| **R52** | With `permissions.webFetchAllowRulesSkipAsk` in managed settings, a WebFetch allow rule wins over an ask rule for all other sites. | changelog 2.1.345: "Added `permissions.webFetchAllowRulesSkipAsk` to managed settings" | in |

Acceptance examples:

- R3: Given a trusted workspace whose user, project and local files each set `model`, when `ryuzi -p` runs, then the local file's Model is sent, as `tests/fixtures/settings/model-precedence-print.json` records.
- R9: Given a project file whose `permissions.allow` is a string, when a print run starts, then nothing from that file applies, its `env` included, and the user file still applies, as `tests/fixtures/settings/settings-schema-errors-print.json` records.
- R15: Given a user allow rule and a project ask rule for the same Bash call, when a print run calls Bash, then the call is denied with `Claude requested permissions to use Bash, but you haven't granted it yet.` and the exit status is 0.
- R33: Given a fresh profile and an untrusted folder, when the shell starts and No is chosen, then the process exits, the profile records nothing and no request was sent.
- R36: Given an untrusted workspace whose project file holds one allow rule, when a print run ends with a text-only reply, then stderr holds `Ignoring 1 permissions.allow entry …`, as `tests/fixtures/settings/untrusted-project-values.json` records.
- R42: Given `--add-dir` naming a folder and a user file naming another, when a print run reads a file in each, then both reads run without asking.

Notes on the rows:

- R3 owns how sources combine. The keys whose combination the register measured belong to other families: `model` (F04), `permissions.defaultMode` and `disableBypassPermissionsMode` (F08) and `hooks` (F10). They cite R3 for the precedence.
- R4 owns `env` as a settings mechanism. The variables it sets belong to the families that read them; `ANTHROPIC_CUSTOM_HEADERS` and its control characters are F04's.
- R15 to R22 own the rules. The prompt that asks, the permission modes and the denial records belong to F08 and F01 (`f01/R33`).
- R38 owns the trust gate for hooks and tool servers. The hooks themselves are F10's and the project server question is F11's.
- R43 owns the grant. The environment update that announces an added folder is F07's environment information.
- The register part also holds rows whose subject is another family: the status line command (F02), `/vim` and the output style list (F02 and F10), `/status` and `/cost` (F04), the Model origin notice and the detailed view (F04 and F02) and Ctrl+D in the detailed view (F02). Those families cite the register rows; no row here owns them.

## Current state

The survey of 2026-12-17 traced 43 capabilities over F07 and F09 (notes in the run's research folder of the main checkout, `ref-f07-f09.md` and its detail file). For F09:

- The three file sources, their precedence for `model`, `env` and the permission rules, the trust dialog and its scope, concurrent trust grants and the print-mode untrusted notices are delivered and pinned by `apps/cli/tests/print.rs`, `apps/cli/tests/terminal_shell.rs` and `apps/cli/tests/tool_loop.rs`.
- The permission rule forms, `--allowedTools`, `--disallowedTools`, `--add-dir` and `permissions.additionalDirectories` are delivered for the measured print cases. The `/permissions` panel and `/add-dir` are built, and several of their later fixtures are compared by no test.
- An invalid file is skipped, and the Settings Error dialog works, but print mode writes no notice for a skipped file.
- `--settings` is accepted only to turn bypass mode off. `--setting-sources` and `--restricted` are shown in help only, and `--safe-mode` turns every customization source off (R7). File-based managed settings, policy helpers and the source locks are not built, and `/config` does not run.
- Ryuzi withholds more than the reference in an untrusted print run: values that change a request's destination or credentials (ADR 0006), and project hooks and servers (ADR 0052).
- The verbatim register part of this family is [research/register.md](research/register.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Ryuzi's profile is `~/.ryuzi/` with `~/.ryuzi.json` (ADR 0004), and its project settings are `.ryuzi/settings.json` and `.ryuzi/settings.local.json` (ADR 0005); its git excludes rule is `**/.ryuzi/settings.local.json`.
- Ryuzi never requests remote managed settings or policy limits (ADR 0016). File-based managed settings stay in this family at Ryuzi's own locations. They are measured now in a disposable Docker container that runs the reference's Linux build of version 2.1.358, with `/etc/claude-code` written inside the container (product-parity/D35). Nothing is written to a folder or a registry key of the development machine. The Windows folder path and the HKLM and HKCU policy keys stay on static reading until a disposable Windows machine exists.

## Approaches considered

1. **One row per observable capability, with keys and variables of one behaviour grouped (chosen).** The source locks, the managed composition keys and the launcher-only keys each share a row, and the surface list still names every key. Each group can be delivered and ticketed as one piece.
2. One row per setting key. Rejected: rows that differ only in a name, and tickets that cut the same settings reader many ways.
3. Every key of the settings schema in F09. Rejected: the root spec gives a key to the family whose behaviour it changes, and F09 owns only the keys whose behaviour is settings and policy themselves (product-parity, "Ownership in practice").

## Design

### Ownership in this family

- F09's setting keys are those whose behaviour is a source, its precedence, a permission rule, managed policy, trust or the working directories: `$schema`, `env`, `permissions` with `allow`, `ask`, `deny`, `additionalDirectories` and the working-directory keys, the managed composition keys, the policy helpers and the source locks (D1).
- Keys that set or restrict a permission mode belong to F08, because permission modes are F08's subject and F08 comes first: `permissions.defaultMode`, `permissions.disableBypassPermissionsMode`, `permissions.disableAutoMode`, `permissions.denyInsteadOfPrompting` and `skipDangerousModePermissionPrompt` (D2).
- A managed allowlist or denylist of one feature's items belongs to that feature's family, such as `allowedMcpServers` (F11), `allowedMarketplaces` (F10) or `availableModels` (F04). A key that locks a whole surface to managed sources is F09's (D3).
- F09's root options are `--settings`, `--setting-sources`, `--safe-mode`, `--restricted`, `--add-dir`, `--allowedTools`, `--disallowedTools`, `--managed-settings`, `--managed-settings-in-initialize`, `--ignore-persisted-trust` and `--project-config-root` (D4). The options of the `agents` subcommand that share these flags are F12's (product-parity/D45).
- F09's slash commands are `/permissions`, `/add-dir` and `/config` (D5).
- The host-only items (the editor extension's subcommands, `--ignore-persisted-trust`, `--project-config-root` and the launcher-only keys) are deferred to the server and web-app phase with Ryuzi's own hosts (D6).

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F09 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- An option Ryuzi parses but does not implement (`--setting-sources`, `--restricted`) is refused with `ryuzi: unsupported invocation` and exit 1 until its row is delivered. The reference accepts it; the ledger row states the gap.
- A project value that would broaden authority in an untrusted workspace (an allow rule, an added directory, a tracked local file's grants) is dropped with a notice, never applied silently.
- Managed settings are unmeasured until their tickets record them in the disposable Docker container, which writes no folder or registry key of the development machine (product-parity/D35). Until then their gap names that measurement. The Windows folder path and the HKLM and HKCU policy keys stay on static reading until a disposable Windows machine exists.
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.

## Testing decisions

- The seams are AS1 (print runs with pipes and a fresh profile: stderr notices, exit status, requests and settings files) and AS2 on conhost (the trust dialog, the Settings Error dialog, `/permissions` and `/add-dir`), as the root spec defines them.
- Rule decisions are compared at AS1 with the mock Provider queuing tool calls, against the fixtures under `tests/fixtures/settings/`.
- Trust records and settings writes are compared at AS4 in a temporary profile and workspace.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 33 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 33.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | F09's setting keys are those whose behaviour is a settings source, its precedence, a permission rule, managed policy, trust or the working directories; the other keys of the schema go to the families of their behaviour | this reading; every schema key in F09 | this reading | agent's call |
| D2 | The keys that set or restrict a permission mode (`permissions.defaultMode`, `permissions.disableBypassPermissionsMode`, `permissions.disableAutoMode`, `permissions.denyInsteadOfPrompting`, `skipDangerousModePermissionPrompt`) belong to F08, which is first in family order | F08; F09 | F08 | agent's call |
| D3 | A managed allowlist or denylist of one feature's items belongs to that feature's family; a key that locks a whole surface to managed sources (`allowManaged*Only`, `strictPluginOnlyCustomization`) belongs to F09 | this split; every managed key in F09 | this split | agent's call |
| D4 | `--safe-mode` and `--restricted` belong to F09, because each decides which settings sources apply; `--bare` is left to F10, whose hooks and plugins it switches off first | F09; the families of each customization | F09 | agent's call |
| D5 | `/config` belongs to F09 as the settings panel; `/status` is left to F04, whose account, Model and usage it shows | F09; F02 | F09 | agent's call |
| D6 | The items that only an editor or desktop host uses are `deferred: server and web-app phase` under product-parity/D17 | deferred; in | deferred | agent's call |
| D7 | The source locks, the managed composition keys, the policy helpers and the launcher-only keys each share one row | grouped; one row per key | grouped | agent's call |
| D8 | F09's environment variables are the names of the two env-var searches that name the profile folder, safe or restricted mode, managed or remote settings, persisted trust, the state file's lock or the settings hint; the other names are left to the families that read them | this filter; every name read one by one | this filter | agent's call |
| D9 | The register rows of this family's part whose subject is another family (status line, `/vim`, output styles, `/status`, `/cost`, the Model origin notice and the detailed view) are cited by those families, and no F09 row owns them | cite from their families; own them here | cite from their families | agent's call |
| D10 | The rows R2, R3, R4, R16, R20 and R33 say what 2.1.358 does where its changelog changes them (product-parity/D50), and R49 to R52 are its new capabilities. Each sentence cites its entry, and the ledger names the ticket that builds it | change the rows; keep the rows of 2.1.337 | change the rows | agent's call |
| D11 | R8 and R45 name the whole effect of restricted mode and of the two block keys, as the texts of 2.1.337 give it. The rows named a part, and the tickets left the rest out of scope for that reason | name the whole effect; a row for each effect | name the whole effect | agent's call |
| D12 | The trust that a worktree of another repository needs (R51) is F09's, because workspace trust is F09's subject; the worktree tools stay F12's. Trust for a background Session stays f12/R39's, and the project files that link to a network share F10's and F11's | F09; F12 | F09 | agent's call |
| D13 | The `sandbox` keys are F08's, as D1 has it. While Ryuzi has no sandbox, F09's tickets treat them as any other key: they are read, checked, merged and kept. Only `sandbox.enabled` and `sandbox.failIfUnavailable` act, as f08/R46 says (product-parity/D52). The variable with which a user says that the whole program runs in a sandbox, and that stands for trust, is f08/R62 | read, checked and kept; refused; not read | read, checked and kept | owner ruling, 2027-01-01, for what acts; agent's call for the rest |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 33).

## Out of scope

- The effect of the keys other families own (D1, D2, D3).
- The permission prompts and the permission modes: F08.
- The hooks themselves and the project server question: F10 and F11.
- Organizational policy from the vendor's account services: F14 (product-parity/D10).

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0005](../../adr/0005-project-settings-under-ryuzi-directory.md), [0006](../../adr/0006-ignore-untrusted-routing-settings-in-print-mode.md), [0016](../../adr/0016-no-remote-managed-settings-or-policy-requests.md), [0045](../../adr/0045-write-nothing-before-an-input-error.md), [0052](../../adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), [0078](../../adr/0078-measure-managed-settings-in-a-disposable-container.md)
