# Surface: F15 Distribution and support

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F15, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `import --dry-run` | option | chunk-sk23fbq3.js: ".option("--dry-run","Show what would be imported without writing anything")" | R20 |
| `import --yes` | option | chunk-sk23fbq3.js: ".option("--yes","Skip the interactive picker." | R20 |
| `install --force` | option | chunk-sk23fbq3.js: ".option("--force","Install even if already installed")" | R14 |
| `project purge --all` | option | chunk-sk23fbq3.js: ".option("--all","Delete data for every project" | R21 |
| `project purge --dry-run` | option | chunk-sk23fbq3.js: ".option("--dry-run","List what would be deleted without deleting anything")" | R21 |
| `project purge --interactive / -i` | option | chunk-sk23fbq3.js: ".option("-i, --interactive","Ask before deleting each item")" | R21 |
| `project purge --yes / -y` | option | chunk-sk23fbq3.js: ".option("-y, --yes","Skip confirmation prompt")" | R21 |
| `purge --all` | option | chunk-sk23fbq3.js: ".option("--all","Delete data for every project" | R21 |
| `purge --dry-run` | option | chunk-sk23fbq3.js: ".option("--dry-run","List what would be deleted without deleting anything")" | R21 |
| `purge --interactive / -i` | option | chunk-sk23fbq3.js: ".option("-i, --interactive","Ask before deleting each item")" | R21 |
| `purge --yes / -y` | option | chunk-sk23fbq3.js: ".option("-y, --yes","Skip confirmation prompt")" | R21 |
| `doctor` | subcommand | chunk-sk23fbq3.js: "s.command("doctor").description("Check the health of your Claude Code installation." | R1 |
| `import` | subcommand | chunk-sk23fbq3.js: "s.command("import").argument("[source]","Which agent to import from (codex, gemini, cursor)")" | R20 |
| `install` | subcommand | chunk-sk23fbq3.js: "s.command("install [target]").description("Install the Claude Code native build." | R14 |
| `project` | subcommand | chunk-sk23fbq3.js: "o.command("project",{hidden:!0}).description(Dn)" | R21 |
| `project purge` | subcommand | chunk-sk23fbq3.js: "The old name still works for now." | R21 |
| `purge` | subcommand | chunk-sk23fbq3.js: "o.command("purge [path]",{hidden:g})" | R21 |
| `update` | subcommand | chunk-sk23fbq3.js: "s.command("update").alias("upgrade").description("Check for updates and install if available;" | R15 |
| `/changelog` | slash-command | changelog 2.1.345: "Changed `/release-notes` to `/changelog`, which shows what's new since your last update" | R19 |
| `/doctor` | slash-command | chunk-q28p4etq.js: "Health-check your setup and fix issues: installation, unused extensions" | R11 |
| `/heapdump` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"heapdump",description:"Dump the JS heap to the Desktop;" | R12 |
| `/import` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"import",description:"Import config from another AI coding agent"" | R26 |
| `/install` | slash-command | chunk-ke89sfnf.js: "type:"local-jsx",name:"install",description:"Install Claude Code native build"" | R14 |
| `/release-notes` | slash-command | chunk-apeq4vjx.js: "description:"View release notes",name:"release-notes",type:"local-jsx"" | R19 |
| `/restart` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"restart",aliases:["update"]" | R18 |
| `autoUpdatesChannel` | setting-key | chunk-w5hzhzjk.js: "autoUpdatesChannel:()=>B(["latest","stable","rc"]).optional().describe("Release channel for auto-updates" | R16 |
| `downloadsMirrorUrl` | setting-key | chunk-w5hzhzjk.js: "downloadsMirrorUrl:()=>n().optional().describe("Anthropic-run mirror from which native installs download" | R15 |
| `minimumVersion` | setting-key | chunk-w5hzhzjk.js: "minimumVersion:()=>n().optional().describe("Minimum version to stay on - prevents downgrades" | R16 |
| `requiredMaximumVersion` | setting-key | chunk-w5hzhzjk.js: "requiredMaximumVersion:()=>n().optional().describe("Maximum Claude Code version allowed to start." | R17 |
| `requiredMinimumVersion` | setting-key | chunk-w5hzhzjk.js: "requiredMinimumVersion:()=>n().optional().describe("Minimum Claude Code version required to start." | R17 |
| `BUN_INSTALL` | env-var | chunk-gw03y702.js: "BUN_INSTALL:()=>" | R7 |
| `CLAUDE_CODE_AUTOUPDATER_DISABLED_BY_HOST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTOUPDATER_DISABLED_BY_HOST:()=>" | R16 |
| `CLAUDE_CODE_DEV_RAW_CHANGELOG_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DEV_RAW_CHANGELOG_URL:()=>" | R25 |
| `CLAUDE_CODE_DOWNLOAD_DEADLINE_MS_FOR_TESTING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DOWNLOAD_DEADLINE_MS_FOR_TESTING:()=>" | R25 |
| `CLAUDE_CODE_NATIVE_APP_BUNDLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NATIVE_APP_BUNDLE:()=>" | R14 |
| `CLAUDE_CODE_PACKAGE_MANAGER_AUTO_UPDATE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PACKAGE_MANAGER_AUTO_UPDATE:()=>" | R16 |
| `DISABLE_AUTOUPDATER` | env-var | chunk-gw03y702.js: "DISABLE_AUTOUPDATER:()=>" | R16 |
| `DISABLE_DOCTOR_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_DOCTOR_COMMAND:()=>" | R11 |
| `DISABLE_INSTALLATION_CHECKS` | env-var | chunk-25gsfr1p.js: "if(Ie(process.env.DISABLE_INSTALLATION_CHECKS))return[]" | R7 |
| `DISABLE_UPDATES` | env-var | chunk-gw03y702.js: "DISABLE_UPDATES:()=>" | R15 |
| `ENABLE_LOCKLESS_UPDATES` | env-var | chunk-gw03y702.js: "ENABLE_LOCKLESS_UPDATES:()=>" | R25 |
| `ENABLE_PID_BASED_VERSION_LOCKING` | env-var | chunk-gw03y702.js: "ENABLE_PID_BASED_VERSION_LOCKING:()=>" | R25 |
| `/checkup` | other | chunk-qz62vwve.js: "var pBo={name:"doctor",aliases:["checkup"]}" | R11 |
| `/changelog --json` | other | strings 2.1.358: "Add a word to narrow the search, or --json to list them all." | R19 |
| `/doctor prompt-audit` | other | changelog 2.1.354: "Improved `/doctor prompt-audit` to check saved memories and find writing-style rules" | R11 |
| `API connectivity` | other | chunk-4kzdaxvx.js: ""API connectivity",...C??["- Not tested: an internal error stopped this test"]" | R8 |
| `API provider: (chosen by your organization)` | other | chunk-4kzdaxvx.js: "API provider: ${VSt(m)} (chosen by your organization)" | R10 |
| `Another Claude process is running.` | other | chunk-4mkdnxwh.js: "Another Claude process${a} is running. Try again in a moment." | R15 |
| `Auto-update channel:` | other | chunk-4kzdaxvx.js: "Auto-update channel: ${A==="rc"?"slow":A}" | R7 |
| `Auto-updates:` | other | chunk-4kzdaxvx.js: "Auto-updates: ${a.packageManager?"Managed by package manager":p(a.autoUpdates)}" | R7 |
| `Claude Code doctor` | other | chunk-4kzdaxvx.js: "c=["Claude Code doctor",""" | R1 |
| `Claude Code successfully installed!` | other | chunk-ke89sfnf.js: "children:"Claude Code successfully installed!"" | R14 |
| `Claude in Chrome` | other | changelog 2.1.353: "Added a Claude in Chrome section to `claude doctor`" | R10 |
| `Commit:` | other | chunk-4kzdaxvx.js: "GIT_SHA?[`Commit: ${" | R6 |
| `Config install method:` | other | chunk-4kzdaxvx.js: "Config install method: ${p(a.configInstallMethod)}" | R7 |
| `Couldn't update because claude.exe is in use.` | other | chunk-4mkdnxwh.js: "n't update because claude.exe is in use. Close other Claude Code sessions" | R15 |
| `Environment variables` | other | chunk-4kzdaxvx.js: "yellow(iy("Environment variables",""))" | R4 |
| `Fix:` | other | chunk-4kzdaxvx.js: "  Fix: ${p(i.fix)}" | R2 |
| `For a full setup checkup that can also fix issues, run /doctor` | other | chunk-4kzdaxvx.js: "For a full setup checkup that can also fix issues, run /doctor" | R11 |
| `Invalid settings` | other | chunk-4kzdaxvx.js: "yellow(iy("Invalid settings",""))" | R2 |
| `Invoked:` | other | chunk-4kzdaxvx.js: "Invoked: ${p(a.invokedBinary)}" | R7 |
| `Last update attempt:` | other | chunk-4kzdaxvx.js: "Last update attempt: ${q(a.lastUpdateResult)}" | R7 |
| `Managed settings (remote)` | other | chunk-4kzdaxvx.js: "Managed settings (remote): ${p(NCo(h))}" | R9 |
| `Managed settings (cached)` | other | chunk-4kzdaxvx.js: "Managed settings (cached): ${p(S)}" | R9 |
| `Managed settings (fetched)` | other | chunk-4kzdaxvx.js: "Managed settings (fetched): ${p(i)}" | R9 |
| `Memory used by macOS's file-watching service (fseventsd):` | other | strings 2.1.358: "Memory used by macOS's file-watching service (fseventsd):" | R28 |
| `Multiple installations found` | other | chunk-4kzdaxvx.js: "yellow(iy("Multiple installations found",""))" | R7 |
| `No installation issues found.` | other | chunk-4kzdaxvx.js: "UM("No installation issues found.",""))" | R2 |
| `Organization policy` | other | chunk-4kzdaxvx.js: "Organization policy: ${p(Vps(Kps()))}" | R10 |
| `Package manager:` | other | chunk-4kzdaxvx.js: "Package manager: ${p(a.packageManager)}" | R7 |
| `Path:` | other | chunk-4kzdaxvx.js: "Path: ${p(a.installationPath)}" | R7 |
| `Permission rules that may not work as written` | other | chunk-4kzdaxvx.js: "yellow(iy("Permission rules that may not work as written",""))" | R3 |
| `Platform:` | other | chunk-4kzdaxvx.js: ""Platform: win32-x64"" | R6 |
| `Remote Control` | other | chunk-4kzdaxvx.js: "c.push("","Remote Control")" | R10 |
| `Running:` | other | chunk-4kzdaxvx.js: "Running: ${a.installationType} (${a.version})" | R6 |
| `Search:` | other | chunk-4kzdaxvx.js: "Search: ${a.ripgrepStatus.working?"OK":"Not working"}" | R6 |
| `Shell start, without startup files:` | other | strings 2.1.358: "Shell start, without startup files:" | R27 |
| `Suggested fix:` | other | chunk-4kzdaxvx.js: "  Suggested fix: ${p(i.suggestion)}" | R2 |
| `The update target is capped at` | other | chunk-4mkdnxwh.js: "The update target is capped at ${n} by a server-side version policy" | R15 |
| `Updates are disabled by your administrator.` | other | chunk-4mkdnxwh.js: "Updates are disabled by your administrator. Contact your IT team to get the latest version." | R15 |
| `Your organization requires version or older.` | other | chunk-0ky9nj1r.js: "Your organization requires version ${n} or older." | R17 |
| `is not yet available in this build.` | other | chunk-apeq4vjx.js: "is not yet available in this build. Run" | R20 |
| `answered HTTP` | other | chunk-4kzdaxvx.js: "answered HTTP ${n.status} in ${n.elapsedMs} ms" | R8 |
| `is older than the minimum version required by your organization` | other | chunk-0ky9nj1r.js: "is older than the minimum version required by your organization (${r})." | R17 |


## Completeness

Searched on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec. After the verification's changes the searches were run again (see [verification.md](verification.md), "Rerun of the searches"): every count below equals the root spec's count of 2026-12-18.

- `option`: 124 registrations and 121 option-class lines. F15 takes no root option. It takes the options of its subcommands: `install --force`, `import --dry-run` and `import --yes`, and the four options that one function of `chunk-sk23fbq3.js` registers on both `purge` and its hidden old name `project purge` (11 rows).
- `subcommand`: 77 registrations. F15 takes `doctor`, `install [target]`, `update` (alias `upgrade`), `import`, `purge [path]`, `project` and `project purge`. The `install` and `uninstall` of `sandbox` are F08's, the `install <plugin>`, `uninstall <plugin>`, `update <plugin>` and `update [name]` of `plugin` are F10's, and `import-conversations` is F06's.
- `slash-command`: 101 names. F15 takes `/heapdump`, `/import`, `/install` and `/restart`; `/bug` and `/feedback` matched too and are F14's (the run's ownership ruling of 2026-12-18). Reading the descriptors whose `name` follows other fields added `/release-notes` (`chunk-apeq4vjx.js`), and reading the bundled prompt commands added `/doctor` (`chunk-q28p4etq.js`, registered through a helper with the name of `chunk-qz62vwve.js`). `/import` has two descriptors in `chunk-apeq4vjx.js`, an interactive one and a non-interactive one; both are R20's. `/import` and `/restart` are enabled only by the vendor's flag service, and their rows are withdrawn (R26, R18). `/upgrade` was read and left to F04, `/powerup` and `/project` to their families.
- `keybinding-action`: 178 strings. None is F15's: the `feedbackSurvey:*` actions are F02's.
- `setting-key`: 237 members. F15 takes `autoUpdatesChannel`, `minimumVersion`, `requiredMinimumVersion`, `requiredMaximumVersion` and `downloadsMirrorUrl`, chosen by reading every member whose name holds `update`, `install`, `channel`, `version`, `doctor`, `cleanup`, `purge`, `release`, `platform`, `migrat` or `import`. `cleanupPeriodDays` and `desktopSessionCleanupPeriodDays` are F06's (transcript retention), `preferredNotifChannel` F02's, `channelsEnabled` and `allowedChannelPlugins` F11's (tool server channels), and `version` and `channels` are members of the plugin manifest (F10).
- `env-var`: 1427 registry names and 390 `process.env` names, 1547 distinct. The names holding `UPDAT`, `INSTALL`, `DOCTOR`, `PURGE`, `UNINST`, `CHANNEL`, `VERSION`, `MIGRAT`, `IMPORT`, `RELEASE`, `NATIVE`, `PACKAGE`, `BUG`, `FEEDBACK`, `HEAP`, `DIAGNOS`, `ERROR_REPORT`, `DOWNLOAD`, `RESTART`, `NPM`, `SUPPORT`, `PLATFORM`, `LAUNCHER`, `BINARY`, `LOCK`, `STALL`, `AUTOUPD`, `DOWNGRADE`, `STABLE`, `LATEST`, `PROFILE`, `CONFIG_DIR` or `HOME` were listed (118 names in the rerun). Each name whose code was in doubt was read where the modules use it; 11 of them are F15's, and `CLAUDE_CODE_DEV_RAW_CHANGELOG_URL`, which no filter word matches, was found by reading the release-notes code, so 12 are F15's. `CLAUDE_CODE_SEND_FEEDBACK`, `DISABLE_BUG_COMMAND` and `DISABLE_FEEDBACK_COMMAND` matched too and are F14's (the run's ownership ruling of 2026-12-18). `DISABLE_UPDATES`, `DISABLE_DOCTOR_COMMAND`, `CLAUDE_CODE_NATIVE_APP_BUNDLE` and the internal names of R25 are registry names only; `DISABLE_INSTALLATION_CHECKS` is a `process.env` name only.
- `hook-event`: 35 names. None is F15's; `Setup` is F10's.
- `tool`: 52 files and 93 definitions. None is F15's. `tool-input-key` was not read for F15, because F15 owns no tool.
- `message-subtype`: 83 type and subtype pairs and 5 result variants. All are F01's.
- `control-subtype`: 111 and 177. None is F15's: `submit_feedback` and `submit_survey_feedback` are F11's.
- `other`: the `doctor` report's header, section titles and line labels (`chunk-4kzdaxvx.js`), the alias of `/doctor` (`chunk-qz62vwve.js`), the update messages (`chunk-4mkdnxwh.js`), the install success line (`chunk-ke89sfnf.js`), the version-limit messages (`chunk-0ky9nj1r.js`) the import refusal (`chunk-apeq4vjx.js`), and the commit, `Suggested fix:` and managed settings lines of the report added by the verification, read in the chunks named in their rows.

Up to 2.1.358, on 2027-01-01 (product-parity/D50): the changelog entries of the family were read, and its names were searched in the strings of the two executables. That added `/changelog`, `/changelog --json`, `/doctor prompt-audit`, `Claude in Chrome`, `Shell start, without startup files:` and `Memory used by macOS's file-watching service (fseventsd):`. Names that are joined at run time, as `Another Claude process is running.`, cannot be searched in the strings of 2.1.358 and count as unchanged.

Not reached:

- The env-var names the filter listed and reading gave to other families, or that their name places elsewhere without reading their code: `DISABLE_ERROR_REPORTING` and `CLAUDE_CODE_DIAGNOSTICS_FILE` (telemetry to the vendor and a hosted worker's diagnostics, F14); `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY` and `CLAUDE_CODE_ENABLE_FEEDBACK_SURVEY_FOR_OTEL` (the feedback survey, F02); `FORCE_AUTOUPDATE_PLUGINS`, `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL`, `CLAUDE_CODE_SYNC_PLUGIN*` and `CLAUDE_CODE_PLUGIN_BINARY_ASSETS` (plugins, F10); `CLAUDE_CODE_IDE_SKIP_AUTO_INSTALL`, `CLAUDE_CODE_DESKTOP_APP_VERSION` and `CLAUDE_CODE_DESKTOP_PLUGIN_INSTALL_FRAMES` (hosts, F13); `CLAUDE_RUNNER_UPDATE_BIN`, `CLAUDE_CODE_ENVIRONMENT_RUNNER_VERSION`, `SELF_HOSTED_RUNNER_*` and `CLAUDE_SSH_*` (remote and runner hosts, F13 and F14); `CLAUDE_CODE_DISABLE_WINDOWS_SHELL_LAUNCHER` (the shell tool, F08); `CLAUDE_CODE_CONFIG_LOCK_WAIT_MS`, `CLAUDE_CONFIG_DIR` and the `XDG_*` names (the profile and its files, F09); `SDK_NATIVE_BIN` and `CLAUDE_AGENT_SDK_VERSION` (programmatic clients, F11); `CLAUDE_CODE_HOST_PLATFORM` and `CLAUDE_RUNNER_CLIENT_PLATFORM` (hosts); the certificate names (`*_CERT*`, F04 and F11 networking); the terminal version names (`TERM_PROGRAM_VERSION`, `VTE_VERSION`, `XTERM_VERSION`, `KONSOLE_VERSION`, `TERMUX_VERSION`, F02); `CLAUDE_CODE_STALL_TIMEOUT_MS_FOR_TESTING`, the download stall limit of the reference's tests, which F05 withdraws (f05/R44); `CLAUDE_CODE_PROFILE_STARTUP` and `CLAUDE_CODE_STOP_ON_UNUSABLE_PROFILE`, whose code was not read. These placements are a reading, not a check of the other families' surface lists.
- The doctor report's `Anthropic sign-in:` line (`chunk-4kzdaxvx.js`) is about sign-in, F04's subject, and the warning that a newer version announced by the vendor's service is required (`chunk-ybfb2tsq.js`: "or later is required for your organization") depends on the vendor's service, F14's subject; neither is listed here.
- Names without a filter word whose effect may be F15's were not read one by one.
- The `autoUpdates` and `autoUpdatesProtectedForNative` keys of the reference's global configuration file are not settings-schema members; the auto-updater's migration of them (`chunk-ht86dyvc.js`) belongs with R16 and was not given items.
- The messages of the installer (`chunk-ke89sfnf.js`, `chunk-25gsfr1p.js`, `chunk-vpx0v5ah.js`) and of the updater (`chunk-4mkdnxwh.js`, `chunk-xxmeht65.js`) beyond the rows above were not listed one by one: their rows are deferred, and a ticket after the first release reads them.
- The prompt text of `/doctor` and the release notes text were not listed: Ryuzi writes its own (ADR 0025, ADR 0001).
- The doctor's terminal panel, if any, and the `doctor` handler of `chunk-b1sayfeb.js` were not read beyond the report lines of `chunk-4kzdaxvx.js`.
