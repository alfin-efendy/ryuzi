# Surface: F13 Host handoff

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--deep-link-cwd-b64` | option | chunk-ht86dyvc.js: "new wi("--deep-link-cwd-b64 <b64>","Base64url-encoded working directory (deep-link shell-safe launch paths)"" | R7 |
| `--deep-link-last-fetch` | option | chunk-ht86dyvc.js: "new wi("--deep-link-last-fetch <ms>","FETCH_HEAD mtime in epoch ms, precomputed by the deep link trampoline")." | R7 |
| `--deep-link-origin` | option | chunk-ht86dyvc.js: "new wi("--deep-link-origin","Signal that this session was launched from a deep link").hideHelp()).addOption" | R7 |
| `--deep-link-repo` | option | chunk-ht86dyvc.js: "new wi("--deep-link-repo <slug>","Repo slug the deep link ?repo= parameter resolved to the current cwd")." | R7 |
| `--desktop` | option | chunk-ht86dyvc.js: ".option("--desktop","Open in the Claude Desktop app instead of the terminal (with --continue or --r" | R13 |
| `--ide` | option | chunk-ht86dyvc.js: ".option("--ide","Automatically connect to IDE on startup if exactly one valid IDE is available"" | R9 |
| `edit-memory-settings` | subcommand | chunk-gj0z18zb.js: ".command("edit-memory-settings",{hidden:!0}).allowExcessArguments(!1).description("Apply one memory-settings e" | R17 |
| `worktree-hook` | subcommand | chunk-w0h3sak6.js: ".command("worktree-hook",{hidden:!0}).allowExcessArguments(!1).description("Run the WorktreeCreate or Wo" | R17 |
| `/copy` | slash-command | chunk-apeq4vjx.js: "name:"copy",description:"Copy the last response to clipboard (/copy 2 for the one before)"" | R1 |
| `/desktop` | slash-command | chunk-apeq4vjx.js: "name:"desktop",aliases:["app"],description:"Continue the current session in Claude Desktop"" | R13 |
| `/ide` | slash-command | chunk-apeq4vjx.js: "name:"ide",description:"Manage IDE integrations and show status",argumentHint:"[open]"" | R8 |
| `disableDeepLinkRegistration` | setting-key | chunk-w5hzhzjk.js: "disableDeepLinkRegistration:B(["disable"]).optional().describe("Prevent claude-cli:// protocol handler registration with the OS")" | R5 |
| `sshConfigs` | setting-key | chunk-w5hzhzjk.js: ",sshConfigs:()=>P(u({id:n().describe("Unique identifier for this SSH config. Used to match configs across" | R16 |
| `sshHostCommands` | setting-key | chunk-w5hzhzjk.js: ",sshHostCommands:()=>ce().meta({type:"array"}).optional().describe("SSH connections in Claude Desktop whose ho" | R16 |
| `CLAUDE_CODE_ATTACHMENTS_BY_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ATTACHMENTS_BY_PATH:()=>MR" | R14 |
| `CLAUDE_CODE_AUTO_CONNECT_IDE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_CONNECT_IDE:()=>SC" | R9 |
| `CLAUDE_CODE_AUTOMOUNT_ROOTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTOMOUNT_ROOTS:()=>SR" | R14 |
| `CLAUDE_CODE_COWORK_GUEST_WRITES_CONFIG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COWORK_GUEST_WRITES_CONFIG:()=>Br" | R14 |
| `CLAUDE_CODE_COWORK_MARKS_DISPATCH_SENDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COWORK_MARKS_DISPATCH_SENDS:()=>ar" | R14 |
| `CLAUDE_CODE_COWORK_SAVE_CARDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COWORK_SAVE_CARDS:()=>Mr" | R14 |
| `CLAUDE_CODE_DESKTOP_APP_VERSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_APP_VERSION:()=>wR" | R14 |
| `CLAUDE_CODE_DESKTOP_CLOUD_READ` | env-var | strings 2.1.358: "CLAUDE_CODE_DESKTOP_CLOUD_READ" | R14 |
| `CLAUDE_CODE_DESKTOP_CONNECTOR_NAMES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_CONNECTOR_NAMES:()=>Sr" | R14 |
| `CLAUDE_CODE_DESKTOP_MESSAGE_CARD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_MESSAGE_CARD:()=>Ur" | R14 |
| `CLAUDE_CODE_DESKTOP_MODE_FROM_RECORD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_MODE_FROM_RECORD:()=>pr" | R14 |
| `CLAUDE_CODE_DESKTOP_PLUGIN_INSTALL_FRAMES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_PLUGIN_INSTALL_FRAMES:()=>lr" | R14 |
| `CLAUDE_CODE_DESKTOP_REQUEST_CARD` | env-var | strings 2.1.358: "CLAUDE_CODE_DESKTOP_REQUEST_CARD" | R14 |
| `CLAUDE_CODE_DESKTOP_RESULT_FIRST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_RESULT_FIRST:()=>Nr" | R14 |
| `CLAUDE_CODE_DESKTOP_SKILLS_PLUGIN_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_SKILLS_PLUGIN_DIR:()=>tU" | R14 |
| `CLAUDE_CODE_DESKTOP_SKILL_SWITCHES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_SKILL_SWITCHES:()=>Tr" | R14 |
| `CLAUDE_CODE_DESKTOP_WORKFLOW_LIMIT_WAIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_WORKFLOW_LIMIT_WAIT:()=>cr" | R14 |
| `CLAUDE_CODE_DISABLE_DESKTOP_SHIP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_DESKTOP_SHIP:()=>Se" | R14 |
| `CLAUDE_CODE_EDITOR_CODELIVERY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EDITOR_CODELIVERY:()=>Dr" | R14 |
| `CLAUDE_CODE_HOST_ALLOW_RESETS_DENIAL_STREAK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_ALLOW_RESETS_DENIAL_STREAK:()=>Gp" | R14 |
| `CLAUDE_CODE_HOST_ARTIFACT_TYPE_COMMANDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_ARTIFACT_TYPE_COMMANDS:()=>XC" | R14 |
| `CLAUDE_CODE_HOST_CHECKED_FOLDER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_CHECKED_FOLDER:()=>Xp" | R14 |
| `CLAUDE_CODE_HOST_GATEWAY_LINEAGE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_GATEWAY_LINEAGE:()=>za" | R14 |
| `CLAUDE_CODE_HOST_GUARDS_ARTIFACTS_MCP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_GUARDS_ARTIFACTS_MCP:()=>Zn" | R14 |
| `CLAUDE_CODE_HOST_KEEPS_ROUTE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_KEEPS_ROUTE:()=>br" | R14 |
| `CLAUDE_CODE_HOST_KEPT_ENV` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_KEPT_ENV:()=>Hr" | R14 |
| `CLAUDE_CODE_HOST_NARROWS_SERVED_SETTINGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_NARROWS_SERVED_SETTINGS:()=>Qi" | R14 |
| `CLAUDE_CODE_HOST_OWNED_CONFIG_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_OWNED_CONFIG_DIR:()=>mp" | R14 |
| `CLAUDE_CODE_HOST_OWNED_SPAWN_ENV` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_OWNED_SPAWN_ENV:()=>Cp" | R14 |
| `CLAUDE_CODE_HOST_PLATFORM` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_PLATFORM:()=>Fp" | R14 |
| `CLAUDE_CODE_HOST_PROMPT_SUPERSEDES_RECORD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_PROMPT_SUPERSEDES_RECORD:()=>Ex" | R14 |
| `CLAUDE_CODE_HOST_SCHEDULED_RUN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_SCHEDULED_RUN:()=>Lr" | R14 |
| `CLAUDE_CODE_HOST_SESSION_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_SESSION_ID:()=>dp" | R14 |
| `CLAUDE_CODE_HOST_SHOWS_CONNECTION_NOTICE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_SHOWS_CONNECTION_NOTICE:()=>fp" | R14 |
| `CLAUDE_CODE_HOST_STARTED_AHEAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_STARTED_AHEAD:()=>Kp" | R14 |
| `CLAUDE_CODE_HOST_WORKTREE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_WORKTREE:()=>wp" | R14 |
| `CLAUDE_CODE_HOST_WORKTREE_FENCE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_WORKTREE_FENCE:()=>hp" | R14 |
| `CLAUDE_CODE_HOSTED_DESKTOP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOSTED_DESKTOP:()=>rx" | R14 |
| `CLAUDE_CODE_HOST_HONORS_DEFAULT_TO_NO_IN_DIFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_HONORS_DEFAULT_TO_NO_IN_DIFF:()=>ir" | R14 |
| `CLAUDE_CODE_HOST_READS_NO_BASH_EDIT_DIFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_READS_NO_BASH_EDIT_DIFF:()=>Ir" | R14 |
| `CLAUDE_CODE_HOST_SHORT_SCRATCHPAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_SHORT_SCRATCHPAD:()=>gp" | R14 |
| `CLAUDE_CODE_HOST_SHORT_TEMP_DIRS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_SHORT_TEMP_DIRS:()=>Yp" | R14 |
| `CLAUDE_CODE_IDE_HOST_OVERRIDE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IDE_HOST_OVERRIDE:()=>kp" | R11 |
| `CLAUDE_CODE_IDE_SKIP_AUTO_INSTALL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IDE_SKIP_AUTO_INSTALL:()=>nD" | R10 |
| `CLAUDE_CODE_IDE_SKIP_VALID_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IDE_SKIP_VALID_CHECK:()=>CD" | R11 |
| `CLAUDE_CODE_IS_COWORK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IS_COWORK:()=>ex" | R14 |
| `CLAUDE_CODE_NOTIFICATIONS_HOST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NOTIFICATIONS_HOST:()=>Ql" | R14 |
| `CLAUDE_CODE_OFF_PERSONS_MACHINE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OFF_PERSONS_MACHINE:()=>Tx" | R14 |
| `CLAUDE_CODE_SENDS_VIA_SESSION_SERVICE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SENDS_VIA_SESSION_SERVICE:()=>BA" | R14 |
| `CLAUDE_CODE_SIDE_CHAT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SIDE_CHAT:()=>Lx" | R14 |
| `CLAUDE_CODE_SSE_PORT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SSE_PORT:()=>QN" | R9 |
| `CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS:()=>vC" | R14 |
| `CLAUDE_CODE_USER_DELEGATED_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DELEGATED_SESSION:()=>pI" | R14 |
| `CLAUDE_CODE_USER_DELEGATED_SESSION_ALLOWED_CHECK_MODELS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DELEGATED_SESSION_ALLOWED_CHECK_MODELS:()=>UI" | R14 |
| `CLAUDE_CODE_USER_DELEGATED_SESSION_ANY_CHECK_MODEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DELEGATED_SESSION_ANY_CHECK_MODEL:()=>II" | R14 |
| `CLAUDE_CODE_USER_DELEGATED_SESSION_DIRECT_API` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DELEGATED_SESSION_DIRECT_API:()=>lI" | R14 |
| `CLAUDE_CODE_USER_DELEGATED_SESSION_ROUTINE_SERVER_CHECK_PROVIDERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DELEGATED_SESSION_ROUTINE_SERVER_CHECK_PROVIDERS:()=>xI" | R14 |
| `CLAUDE_CODE_USER_DELEGATED_SESSION_SERVER_CHECK_PROVIDERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DELEGATED_SESSION_SERVER_CHECK_PROVIDERS:()=>iI" | R14 |
| `CLAUDE_SSH_DAEMON_CHILD` | env-var | chunk-gw03y702.js: "CLAUDE_SSH_DAEMON_CHILD:()=>qI" | R16 |
| `CLAUDE_SSH_LOCAL_BINARY` | env-var | chunk-gw03y702.js: "CLAUDE_SSH_LOCAL_BINARY:()=>$I" | R16 |
| `CLAUDE_SSH_RUN_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_SSH_RUN_DIR:()=>oi" | R16 |
| `CLAUDE_SSH_VERSION` | env-var | chunk-gw03y702.js: "CLAUDE_SSH_VERSION:()=>ti" | R16 |
| `DISPLAY` | env-var | chunk-gw03y702.js: "DISPLAY:()=>QA" | R4 |
| `FORCE_CODE_TERMINAL` | env-var | chunk-gw03y702.js: "FORCE_CODE_TERMINAL:()=>IA" | R11 |
| `TERMINAL` | env-var | chunk-gw03y702.js: "TERMINAL:()=>AT" | R15 |
| `WAYLAND_DISPLAY` | env-var | chunk-gw03y702.js: "WAYLAND_DISPLAY:()=>zA" | R4 |
| `--handle-uri` | other | chunk-sk23fbq3.js: "let v=B_e((b)=>b==="--handle-uri")" | R6 |
| `.deep-link-register-failed` | other | chunk-e0vrc82c.js: "let i=o.join(rt(),".deep-link-register-failed")" | R5 |
| `/setup-cowork` | other | chunk-vb2m64mt.js: "ng.";function l(){Xu({name:zzd,aliases:["setup-cowork"],description:i,menuDescription:"Guided setup \u2" | R14 |
| `A link can't fill in /plugin install with a git address. Type it yourself.` | other | chunk-x2q84p4s.js: "A link can't fill in /plugin install with a git address. Type it yourself." | R6 |
| `Always copy full response` | other | chunk-sh96k28f.js: "label:"Always copy full response"" | R2 |
| `Couldn't open a terminal. Make sure a supported terminal app is installed.` | other | chunk-x2q84p4s.js: "Couldn't open a terminal. Make sure a supported terminal app is installed." | R6 |
| `No IDEs with the Claude Code extension found.` | other | chunk-qxc8x148.js: "return p("No IDEs with the Claude Code extension found."),null" | R8 |
| `No assistant message to copy` | other | chunk-sh96k28f.js: "return o("No assistant message to copy"),null" | R1 |
| `No terminal emulator detected` | other | chunk-x2q84p4s.js: "if(!e)return t("No terminal emulator detected",{level:"error"}),!1" | R15 |
| `Usage: /copy [N] where N is 1 (latest), 2, 3,` | other | chunk-sh96k28f.js: "Usage: /copy [N] where N is 1 (latest), 2, 3," | R1 |
| `anthropic.claude-code` | other | chunk-brc4am3v.js: "var Q="anthropic.claude-code";async function Pe(e)" | R10 |
| `autoConnectIde` | other | chunk-48dbct1s.js: "messageIdleNotifThresholdMs:60000,autoConnectIde:!1,autoInstallIdeExtension:!0" | R9 |
| `autoInstallIdeExtension` | other | chunk-brc4am3v.js: "the autoInstallIdeExtension setting is off" | R10 |
| `claude-cli://` | other | chunk-e0vrc82c.js: "Auto-registered claude-cli:// deep link protocol handler" | R5 |
| `closeAllDiffTabs` | other | chunk-brc4am3v.js: "await vri("closeAllDiffTabs",{},e)" | R12 |
| `copied to tmux buffer` | other | chunk-fkfff33e.js: "native:"copied to clipboard","tmux-buffer":"copied to tmux buffer"" | R3 |
| `copy.md` | other | chunk-sh96k28f.js: "var J="response.md",te="copy.md"" | R3 |
| `copyFullResponse` | other | chunk-sh96k28f.js: "if(he==="always"){if(!_e().copyFullResponse)await Ye(ot,u)" | R2 |
| `diffTool` | other | chunk-9mrg4cy5.js: "if(_e().diffTool!=="auto")return null" | R12 |
| `getDiagnostics` | other | chunk-apeq4vjx.js: "callIdeRpc("getDiagnostics",{uri:Y2r(e)},this.mcpClient)" | R12 |
| `githubRepoPaths` | other | chunk-pg6h4z18.js: "s=_e().githubRepoPaths?.[i]??[]" | R19 |
| `ide_connected` | other | chunk-brc4am3v.js: "await e.notification({method:"ide_connected",params:{pid:process.pid}})" | R12 |
| `install-plugin` | other | chunk-by2mydwv.js: "if(t.hostname==="install-plugin")" | R18 |
| `openDiff` | other | chunk-9mrg4cy5.js: "await vri("openDiff",{old_file_path:D,new_file_path:D,new_file_contents:R,tab_name:h},v)" | R12 |
| `response.md` | other | chunk-sh96k28f.js: "var J="response.md",te="copy.md"" | R3 |
| `sent to your terminal's clipboard` | other | chunk-fkfff33e.js: "osc52:"sent to your terminal's clipboard",none:"not copied to clipboard"}" | R3 |

## Completeness

Searched, on 2026-12-18, with the commands of the root spec from the reference's `modules` folder. Every count equals the root spec's count of 2026-12-18:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` options. F13 takes the six root options of its behaviour (spec D11). The option descriptions were filtered by the words IDE, editor, terminal, clipboard, desktop, host, app and deep link, and read; `--ide`, `--desktop` and the four `--deep-link-*` options have their effect in R9, R13 and R7. No subcommand option is F13's.
- `subcommand`: 77. F13 takes the hidden `edit-memory-settings` and `worktree-hook`, which the editor extension and the desktop app run (R17). `mcp add-from-claude-desktop` imports tool servers (F11), `remote-control` is a remotely owned Session (F14), and `edit-chrome-settings` is the browser (F14).
- `slash-command`: 101 names. F13 takes `/copy`, `/desktop` and `/ide`. Reading the 23 files that `rg -l 'type:"(local|local-jsx|prompt)"' .` lists found `/chrome` (name after other fields; F14). `/terminal-setup` is F02's (spec D4).
- `keybinding-action`: 178. None is F13's: `selection:copy`, `chat:externalEditor`, `chat:imagePaste` and `app:toggleTerminal` are F02's.
- `setting-key`: 237 lines. F13 takes `sshConfigs` and `sshHostCommands` (R16). `copyOnSelect` (f02/R22), `editorMode` and `terminalProgressBarEnabled` are F02's, `desktopSessionCleanupPeriodDays` F06's, `desktopMcpServersListScope` F11's and `allowClaudeInChromeWithManagedMcp` F14's. `disableDeepLinkRegistration` is not returned by the search (spec, "Ownership in this family"); it was read in `chunk-w5hzhzjk.js` and listed.
- `env-var`: 1427 registry names and 390 `process.env` names (1547 distinct). The names of the filter of spec D7 were read one by one in the chunks that use them. F13 takes 28.
- `hook-event`: 35 names. None is F13's.
- `tool`: 52 files and 93 definitions. None is F13's: the editor's tools come from the tool server its extension runs (F11), so `tool-input-key` was not read for F13.
- `message-subtype`: 87 items. None is listed: F01 owns every message subtype (f01 D1).
- `control-subtype`: 111 and 177. None is F13's: they belong to F11.
- `other`: read in the chunks named in the rows: the `/copy` command of `chunk-sh96k28f.js`, the copy paths of `chunk-g2fmx5fx.js` and `chunk-fkfff33e.js`, the deep link handler of `chunk-x2q84p4s.js` and `chunk-e0vrc82c.js`, the editor integration of `chunk-brc4am3v.js`, `chunk-9mrg4cy5.js` and `chunk-qxc8x148.js`, and the global configuration keys of `chunk-48dbct1s.js`.

Added on 2027-01-01 for 2.1.358 (product-parity/D50): `CLAUDE_CODE_DESKTOP_CLOUD_READ` and `CLAUDE_CODE_DESKTOP_REQUEST_CARD` are new in its strings. `CLAUDE_CODE_COWORK_MARKS_DISPATCH_SENDS` is no longer there; its row belongs to the deferred R14, whose phase checks the name with a run. The nine changelog entries of this family concern the editor, the desktop app and the Linux clipboard, which are deferred. `githubRepoPaths` and `install-plugin` were read in 2.1.337 and had no row.

Not reached:

- Names of the env-var filter left to other families after reading: `CLAUDE_CODE_HOST_AUTH_ASK_AT_START`, `CLAUDE_CODE_HOST_AUTH_ENV_VAR`, `CLAUDE_CODE_HOST_AUTH_REFRESH_TIMEOUT_MS`, `CLAUDE_CODE_HOST_CREDS_FILE`, `CLAUDE_CODE_HOST_STARTED_TO_SIGN_IN` and `CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST` (sign-in and credentials, F04); `CLAUDE_CODE_HOST_WORKTREE`, `CLAUDE_CODE_HOST_WORKTREE_FENCE` and `CLAUDE_CODE_HOST_SCHEDULED_RUN` (worktrees and scheduling, F12); `CLAUDE_CODE_HOST_SKILL_CATALOG` and `CLAUDE_CODE_HOST_FIRST_TURN_PLUGIN_FETCH_TIMEOUT_MS` (skills and plugins, F10); `CLAUDE_CODE_HOST_OWNED_CONFIG_DIR`, `CLAUDE_CODE_HOST_CHECKED_FOLDER` and `CLAUDE_CODE_HOST_NARROWS_SERVED_SETTINGS` (settings sources and trust, F09); `CLAUDE_CODE_HOST_ALLOW_RESETS_DENIAL_STREAK` (permission prompts, F08); `CLAUDE_CODE_HOST_SESSION_ID`, `CLAUDE_CODE_HOST_PLATFORM`, `CLAUDE_CODE_HOST_SHOWS_CONNECTION_NOTICE`, `CLAUDE_CODE_HOST_STARTED_AHEAD`, `CLAUDE_CODE_HOST_PROMPT_SUPERSEDES_RECORD`, `CLAUDE_CODE_MCP_APPS_HOST` and `CLAUDE_CODE_TERMINAL_MCP_TOOLS` (the programmatic host and tool servers, F11); `CLAUDE_CODE_HOST_ARTIFACT_TYPE_COMMANDS`, `CLAUDE_CODE_HOST_GUARDS_ARTIFACTS_MCP`, `CLAUDE_CODE_HOST_KEEPS_ROUTE`, `CLAUDE_CODE_HOST_KEPT_ENV`, `CLAUDE_CODE_HOST_GATEWAY_LINEAGE`, `CLAUDE_CODE_HOST_OWNED_SPAWN_ENV`, the `CLAUDE_CODE_REMOTE_TOOLS_*` names, `CLAUDE_ARTIFACT_HOST_GRANT` and `CLAUDE_RUNNER_HOST_DISABLES_AUTO_MODE` (artifacts, remote Sessions and runners, F14); `CLAUDE_CODE_AUTOUPDATER_DISABLED_BY_HOST` (update, F15); `CLAUDE_PTY_HOST_EXEC`, `CLAUDE_PTY_HOST_NO_STABLE_PATH` and the other `CLAUDE_PTY_*` names (the background terminal host, F12); `CURSOR_TRACE_ID`, `VSCODE_GIT_ASKPASS_MAIN` and `GNOME_TERMINAL_SERVICE` (terminal identification, F02); `WSL_DISTRO_NAME` and `WSL_INTEROP` (platform detection, read for more than the clipboard); `CLAUDE_CODE_PLUGIN_REMOTE_MCP_REACHABLE_HOSTS_HINT`, `CLAUDE_CODE_PROXY_RESOLVES_HOSTS`, `CLAUDE_CODE_AGENT_PROXY_GIT_HOSTS`, `CLAUDE_GATEWAY_IDP_CONNECT_BY_HOSTNAME` and `CLAUDE_CODE_WORKSPACE_HOST_PATHS`, whose `HOST` is a network host or a telemetry label.
- Env-var names without one of the filter's words whose effect may still be F13's were not read.
- The texts of the `/ide` and `/desktop` panels, and the desktop app's handoff protocol, were not listed one by one: their rows are deferred, and their measurements wait for Ryuzi's own hosts (product-parity/D18).
- The copy paths on macOS (`pbcopy`) were read and not listed as items; they are part of R3's native path on that platform.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 48 rows here (6 `option`, 2 `subcommand`, 3 `setting-key`, 36 `env-var`, 1 `other`) under R3, R7, R9, R13, R14, R16, R17. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
