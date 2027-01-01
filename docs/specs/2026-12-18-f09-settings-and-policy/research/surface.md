# Surface: F09 Settings and policy

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F09, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--add-dir` | option | chunk-ht86dyvc.js: ".option("--add-dir <directories...>","More directories Claude can access").addOption(new" | R42 |
| `--allowedTools / --allowed-tools` | option | chunk-ht86dyvc.js: ".option("--allowedTools, --allowed-tools <tools...>",'Comma or" | R19 |
| `--disallowedTools / --disallowed-tools` | option | chunk-ht86dyvc.js: ".option("--disallowedTools, --disallowed-tools <tools...>",'Comma or" | R19 |
| `--ignore-persisted-trust` | option | chunk-3ttvc3vm.js: "var FDi="--ignore-persisted-trust";function HDi(){return" | R40 |
| `--managed-settings` | option | chunk-ht86dyvc.js: "new wi("--managed-settings <json>","Policy-tier settings JSON from a spawning" | R28 |
| `--managed-settings-in-initialize` | option | chunk-ht86dyvc.js: "new wi("--managed-settings-in-initialize","Read the managed settings from the" | R28 |
| `--project-config-root` | option | chunk-ht86dyvc.js: "new wi("--project-config-root <dir>","Read project settings, .mcp.json and the" | R46 |
| `--restricted` | option | chunk-ht86dyvc.js: ".option("--restricted","Restricted mode: removes the built-in tools that run" | R8 |
| `--safe-mode` | option | chunk-ht86dyvc.js: ".option("--safe-mode","Start with all customizations (CLAUDE.md, skills," | R7 |
| `--setting-sources` | option | chunk-ht86dyvc.js: ".option("--setting-sources <sources>","Comma-separated list of setting sources to load" | R6 |
| `--settings` | option | chunk-ht86dyvc.js: ".option("--settings <file-or-json>","Settings file or JSON string to load" | R5 |
| `edit-permission-rules --json` | option | chunk-gj0z18zb.js: ".requiredOption("--json","Read the edit as JSON from" | R41 |
| `workspace-trust --json` | option | chunk-sk23fbq3.js: ".requiredOption("--json","Write one JSON object to stdout").option("--trust-only","Leave" | R41 |
| `workspace-trust --trust-only` | option | chunk-sk23fbq3.js: ".option("--trust-only","Leave out whether the sandbox limits files" | R41 |
| `edit-permission-rules` | subcommand | chunk-gj0z18zb.js: "s.command("edit-permission-rules",{hidden:!0}).allowExcessArguments(!1).description("Apply" | R41 |
| `workspace-trust` | subcommand | chunk-sk23fbq3.js: "o.command("workspace-trust",{hidden:!0}).allowExcessArguments(!1).description("Report" | R41 |
| `/add-dir` | slash-command | chunk-apeq4vjx.js: "e:"local-jsx",name:"add-dir",description:"Add a working" | R43 |
| `/config` | slash-command | chunk-apeq4vjx.js: "e:"local-jsx",name:"config",description:"Open" | R47 |
| `/permissions` | slash-command | chunk-apeq4vjx.js: "e:"local-jsx",name:"permissions",aliases:["allowed-tools"],description:"Manage allow and" | R23 |
| `$schema` | setting-key | chunk-w5hzhzjk.js: "return{$schema:()=>n().optional().describe("JSON Schema reference for Claude Code" | R9 |
| `additionalDirectoryConfigRoots` | setting-key | chunk-w5hzhzjk.js: ",additionalDirectoryConfigRoots:()=>Te(n(),n().catch("")).optional().catch(void" | R46 |
| `allowManagedHooksOnly` | setting-key | chunk-w5hzhzjk.js: ",allowManagedHooksOnly:()=>M().optional().describe("When true (and set in managed" | R30 |
| `allowManagedMcpServersOnly` | setting-key | chunk-w5hzhzjk.js: ",allowManagedMcpServersOnly:()=>M().optional().describe("When true (and set in managed" | R30 |
| `allowManagedPermissionRulesOnly` | setting-key | chunk-w5hzhzjk.js: ",allowManagedPermissionRulesOnly:()=>M().optional().describe("When true (and set in" | R30 |
| `env` | setting-key | chunk-w5hzhzjk.js: ",env:()=>fe(()=>byl()).describe("Environment variables to set for Claude Code" | R4 |
| `forceRemoteSettingsRefresh` | setting-key | chunk-w5hzhzjk.js: ",forceRemoteSettingsRefresh:()=>M().optional().describe("When set in managed settings," | R31 |
| `managedSourcesBehavior` | setting-key | chunk-w5hzhzjk.js: ",managedSourcesBehavior:()=>B(["first-wins","merge"]).optional().describe('Controls how" | R28 |
| `parentSettingsBehavior` | setting-key | chunk-w5hzhzjk.js: ",parentSettingsBehavior:()=>B(["first-wins","merge"]).optional().describe(" | R28 |
| `permissions` | setting-key | chunk-w5hzhzjk.js: ",permissions:()=>fe(()=>Fi(e)).describe("Tool usage permissions" | R15 |
| `permissions.additionalDirectories` | setting-key | chunk-w5hzhzjk.js: ",additionalDirectories:P(n()).optional().describe("Additional directories to include in" | R42 |
| `permissions.allow` | setting-key | chunk-w5hzhzjk.js: "{allow:P(xi()).optional().describe("List of permission rules for allowed" | R15 |
| `permissions.ask` | setting-key | chunk-w5hzhzjk.js: ",ask:P(mo()).optional().describe("List of permission rules that should always prompt" | R15 |
| `permissions.blockFileToolReadsOutsideWorkingDirectories` | setting-key | chunk-w5hzhzjk.js: ",blockFileToolReadsOutsideWorkingDirectories:M().optional().describe("@internal For the" | R46 |
| `permissions.blockReadsExemptPaths` | setting-key | chunk-w5hzhzjk.js: ",blockReadsExemptPaths:P(n().catch("")).optional().catch(void 0).describe('For the" | R46 |
| `permissions.blockReadsOutsideWorkingDirectories` | setting-key | chunk-w5hzhzjk.js: ",blockReadsOutsideWorkingDirectories:M().optional().describe('Refuse file-tool reads" | R45 |
| `permissions.blockWritesOutsideWorkingDirectories` | setting-key | chunk-w5hzhzjk.js: ",blockWritesOutsideWorkingDirectories:M().optional().describe("Refuse file-tool writes" | R45 |
| `permissions.deny` | setting-key | chunk-w5hzhzjk.js: ",deny:P(mo()).optional().describe("List of permission rules for denied" | R15 |
| `permissions.webFetchAllowRulesSkipAsk` | setting-key | strings 2.1.358: "webFetchAllowRulesSkipAsk" | R52 |
| `permissions.workingDirectoriesAsGiven` | setting-key | chunk-w5hzhzjk.js: ",workingDirectoriesAsGiven:P(n().catch("")).optional().catch(void 0).describe("For the" | R46 |
| `permissions.workingDirectoriesExclude` | setting-key | chunk-w5hzhzjk.js: ",workingDirectoriesExclude:P(n().catch("")).optional().catch(void 0).describe('For the" | R46 |
| `policyHelper` | setting-key | chunk-w5hzhzjk.js: ",policyHelper:()=>a(pn().optional(),(l)=>l&&typeof" | R29 |
| `policyHelpers` | setting-key | chunk-w5hzhzjk.js: ",policyHelpers:()=>a(Rp().optional()).describe(" | R29 |
| `strictPluginOnlyCustomization` | setting-key | chunk-w5hzhzjk.js: ",strictPluginOnlyCustomization:()=>Zi().optional().catch(void 0).describe('When set in" | R30 |
| `wslInheritsWindowsSettings` | setting-key | chunk-w5hzhzjk.js: ",wslInheritsWindowsSettings:()=>M().optional().describe("When set to true in either" | R32 |
| `CLAUDE_CODE_CONFIG_LOCK_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CONFIG_LOCK_WAIT_MS:()=>Up" | R35 |
| `CLAUDE_CODE_CONFIG_PROBE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CONFIG_PROBE:()=>Rp" | R48 |
| `CLAUDE_CODE_CONFIG_WATCH_EVENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CONFIG_WATCH_EVENTS:()=>pp" | R48 |
| `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION:()=>fr" | R28 |
| `CLAUDE_CODE_DISABLE_STARTUP_WORK_GATE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_STARTUP_WORK_GATE:()=>Us" | R48 |
| `CLAUDE_CODE_IGNORE_PERSISTED_TRUST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IGNORE_PERSISTED_TRUST:()=>ap" | R40 |
| `CLAUDE_CODE_JIT_POLICY_AFTER_STARTUP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_JIT_POLICY_AFTER_STARTUP:()=>bx" | R48 |
| `CLAUDE_CODE_MANAGED_CONFIG_PREFETCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MANAGED_CONFIG_PREFETCH:()=>fC" | R31 |
| `CLAUDE_CODE_MANAGED_SETTINGS_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MANAGED_SETTINGS_PATH:()=>Zp" | R27 |
| `CLAUDE_CODE_REMOTE_SETTINGS_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_SETTINGS_PATH:()=>GU" | R31 |
| `CLAUDE_CODE_REMOTE_SETTINGS_POLL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_SETTINGS_POLL_MS:()=>hN" | R31 |
| `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP` | env-var | strings 2.1.358: "CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP" | R50 |
| `CLAUDE_CODE_RESTRICTED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESTRICTED:()=>ix" | R8 |
| `CLAUDE_CODE_SAFE_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SAFE_MODE:()=>Fx" | R7 |
| `CLAUDE_CODE_STOP_ON_UNUSABLE_PROFILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STOP_ON_UNUSABLE_PROFILE:()=>bA" | R48 |
| `CLAUDE_CONFIG_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CONFIG_DIR:()=>uI" | R2 |
| `".config","git","ignore"` | other | chunk-3ttvc3vm.js: "return ct(rn(),".config","git","ignore")}async function" | R14 |
| `Adding a new directory:` | other | chunk-wzsfm6gq.js: "r?"Adding a new directory:":"Moving to a" | R43 |
| `Claude Code didn't start because this folder isn't trusted.` | other | chunk-8znqvxxq.js: "Claude Code didn't start because this folder isn't trusted." | R33 |
| `Claude requested permissions to use` | other | chunk-jr8btpsj.js: "Claude requested permissions to use" | R15 |
| `CLAUDE_CONFIG_DIR needs a full path` | other | strings 2.1.358: "CLAUDE_CONFIG_DIR needs a full path. With ~, each project gets its own config" | R2 |
| `Couldn't save this change to` | other | chunk-jr8btpsj.js: "Couldn't save this change to ${A.join(" and ")}, so it may stop" | R25 |
| `Exit and fix manually` | other | chunk-pvzsm34x.js: "{label:"Exit and fix manually",value:"exit"},{label:"Continue without these" | R12 |
| `hasTrustDialogAccepted` | other | chunk-48dbct1s.js: "disabledMcpjsonServers:[],hasTrustDialogAccepted:!1,hasClaudeMdExternalIncludesApproved:!1" | R33 |
| `Invalid or malformed JSON` | other | chunk-2bzq81y4.js: "l="Invalid or malformed JSON";else l='Expected ${s.expected}," | R11 |
| `localSettingsSeenGitTracked` | other | chunk-hsgr4623.js: "return _e().projects?.[zGe()]?.localSettingsSeenGitTracked===!0}function W(e){let" | R39 |
| `managed-settings.d` | other | chunk-008htpm2.js: "let r=d(n,"managed-settings.d"),a=await w(r,{withFileTypes:!0}).catch(e);if(typeof" | R27 |
| `managed-settings.json` | other | chunk-2bzq81y4.js: "hklm:"the HKLM policy key",file:"managed-settings.json"};function Qt(e,n,o){let" | R27 |
| `MCP rules do not support patterns in parentheses` | other | chunk-w5hzhzjk.js: "MCP rules do not support patterns in parentheses" | R20 |
| `never matches` | other | chunk-cw4tx8gp.js: "rule ${xn(u.ruleValue)} never matches${f===io?"":" | R20 |
| `Settings Error` | other | chunk-pvzsm34x.js: "const k=t?"Settings Error":"Settings Warning",S=t?d:n;let" | R12 |
| `Settings Warning` | other | chunk-pvzsm34x.js: "const k=t?"Settings Error":"Settings Warning"" | R12 |
| `Started without --add-dir` | other | chunk-95501bc6.js: "Started without --add-dir ${P0(Zdt()??"")}" | R42 |
| `the HKLM policy key` | other | chunk-2bzq81y4.js: "plist:"the managed preferences plist",hklm:"the HKLM policy" | R27 |
| `These settings did not load, so nothing in them is in effect` | other | chunk-jweyq8hm.js: "These settings did not load, so nothing in them is in effect," | R10 |
| `This is your home folder, so Yes lasts for this session only.` | other | chunk-8znqvxxq.js: "This is your home folder, so Yes lasts for this session only.";let" | R34 |
| `this workspace has not been trusted` | other | chunk-hsgr4623.js: "this workspace has not been trusted. Run Claude Code interactively here once" | R36 |
| `to let it run without asking` | other | chunk-zd8df33b.js: "to .claude/settings.local.json to let it run without" | R21 |
| `Tool names must start with uppercase` | other | chunk-w5hzhzjk.js: "error:"Tool names must start with uppercase",suggestion:" | R20 |
| `Trust this repository?` | other | strings 2.1.358: "Trust this repository?" | R33 |
| `use an exact value` | other | chunk-w5hzhzjk.js: "allows any command at the * in its value \xB7 use an exact value" | R20 |
| `Where should this rule be saved?` | other | chunk-tghfrfc6.js: ""Where should this rule be saved?":"Where should these" | R24 |
| `Yes, I trust this folder and its repository` | other | chunk-8znqvxxq.js: "ge="Yes, I trust this folder and its repository";function" | R34 |
| `You haven't trusted the repository at` | other | strings 2.1.358: "You haven't trusted the repository at" | R51 |

## Completeness

Searched, on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F09 takes the 11 root options that choose settings sources, managed settings, permission rules, trust or working directories (spec D4), and the three options of its two subcommands. `--permission-mode` and the options that skip permission checks are F08's; `--bare` is F10's (spec D4).
- `subcommand`: 77 `.command(` lines. F09 takes the hidden `workspace-trust` and `edit-permission-rules` (R41). `auto-mode` and its subcommands are F08's.
- `slash-command`: 101 names. F09 takes `/permissions`, `/add-dir` and `/config` (spec D5). `/status` is left to F04 and `/cd` to the family of the working directory's change.
- `keybinding-action`: 178 strings. None is F09's: the keys of the permission prompt are F08's, and the panel's keys are the shared list keys of F02.
- `setting-key`: 237 members (201 top-level members parsed, the spread members read by hand, and the members of the `permissions` object). F09 takes 24 (spec D1, D2, D3). Keys that set or restrict a permission mode are F08's; a managed allowlist or denylist of one feature's items is that feature's family's; `model` and the other keys whose source precedence R3 decides belong to the family of their behaviour. The `sandbox` keys are F08's (f08/R46 and f08/R61).
- `env-var`: 1427 registry names and 390 `process.env` names. F09 takes the 11 names that the filter of spec D8 selects. `CLAUDE_CODE_MANAGED_SETTINGS_PATH` is ignored by the pinned build (product-parity/D35): no module reads its value, so it moves no source. R27 owns it as the variable Ryuzi likewise ignores.
- `hook-event`: 35 names. None is F09's.
- `tool`: 52 files and 93 definitions. None is F09's. `tool-input-key` was not read for F09, because F09 owns no tool.
- `message-subtype`: 83 type and subtype pairs and 5 result variants. None is F09's; they are F01's.
- `control-subtype`: 111 and 177. None is F09's; they belong to F11, which cites the permission-rule and settings requests from its own rows.
- `other`: the managed settings file, folder and policy key names, the settings error dialog and its print notice, the problem message forms, the trust dialog strings and record, the untrusted notices, the tracked-local-file record, the rule validation strings, the panel's save question and warning, the `/add-dir` dialog and notice, the git excludes path and the allow-rule hint, read in the chunks named in their rows.

The changes up to 2.1.358 were read on 2027-01-01 (product-parity/D50): the 29 changelog entries of this family and the strings of the executable. New names with a row above: `permissions.webFetchAllowRulesSkipAsk` and `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP`, and the texts of the new dialog and warnings. No name of this family that 2.1.337 has is missing from the strings of 2.1.358; the item `".config","git","ignore"` is a piece of source code and not a name. The text "MCP rules do not support patterns in parentheses" is missing, as R49 explains.

Not reached:

- The env-var names that the filter of spec D8 did not select were not read one by one. Names whose effect may be F09's but whose name does not show it (for example the host and bridge variables, which F14 reads) are left to the families that read them.
- `CLAUDE_CODE_MOCK_REMOTE_SETTINGS` is not in the registry and was found only by name; it belongs to the withdrawn remote settings of R31 and is not listed.
- The members of managed-only keys nested below the top level of the schema (for example the members of `policyHelper`) were not listed one by one.
- The `/config` list's entries were not listed one by one; each entry's setting key is owned by the family of its behaviour.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 5 rows here (5 `env-var`) under R48. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
