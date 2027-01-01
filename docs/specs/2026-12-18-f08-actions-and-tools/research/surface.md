# Surface: F08 Actions and tools

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F08, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--allow-dangerously-skip-permissions` | option | chunk-ht86dyvc.js: ".option("--allow-dangerously-skip-permissions"" | R30 |
| `--dangerously-skip-permissions` | option | chunk-ht86dyvc.js: ".option("--dangerously-skip-permissions"" | R30 |
| `--enable-auto-mode` | option | chunk-ht86dyvc.js: "new wi("--enable-auto-mode"" | R32 |
| `--inherit-permission-mode` | option | chunk-ht86dyvc.js: "new wi("--inherit-permission-mode <mode>"" | R33 |
| `--permission-mode` | option | chunk-ht86dyvc.js: "new wi("--permission-mode <mode>"" | R29 |
| `--permission-prompt-tool` | option | chunk-ht86dyvc.js: "new wi("--permission-prompt-tool <tool>"" | R34 |
| `--permission-prompts` | option | chunk-ht86dyvc.js: "new wi("--permission-prompts <target>"" | R34 |
| `--plan-mode-instructions` | option | chunk-ht86dyvc.js: "new wi("--plan-mode-instructions <instructions>"" | R28 |
| `--plan-mode-required` | option | chunk-ht86dyvc.js: "new wi("--plan-mode-required"" | R28 |
| `--tools` | option | chunk-ht86dyvc.js: ".option("--tools <tools...>"" | R23 |
| `auto-mode critique --model` | option | chunk-sk23fbq3.js: ".option("--model <model>","Model t" | R32 |
| `auto-mode defaults --label` | option | chunk-sk23fbq3.js: ".option("--label <prefix>"" | R32 |
| `auto-mode reset --yes / -y` | option | chunk-sk23fbq3.js: ".option("-y, --yes" | R32 |
| `sandbox uninstall --json` | option | chunk-sk23fbq3.js: ".option("--json","Print one JSON line: {" | R48 |
| `accept-program` | subcommand | chunk-sk23fbq3.js: ".command("accept-program [path]").description("Let Claude Code run a moved or newly installed program, su" | R48 |
| `auto-mode` | subcommand | chunk-sk23fbq3.js: "s.command("auto-mode").description("Inspect or reset auto mode configuration");_" | R32 |
| `auto-mode config` | subcommand | chunk-sk23fbq3.js: "_.command("config").description("Print the auto mode config in use as" | R32 |
| `auto-mode critique` | subcommand | chunk-sk23fbq3.js: "_.command("critique").description("Get AI feedback on your custom auto mode rule" | R32 |
| `auto-mode defaults` | subcommand | chunk-sk23fbq3.js: "_.command("defaults").description("Print the default auto mode environ" | R32 |
| `auto-mode reset` | subcommand | chunk-sk23fbq3.js: ".command("reset").description("Reset auto mode to its defaul" | R32 |
| `edit-sandbox-settings` | subcommand | chunk-gj0z18zb.js: "s.command("edit-sandbox-settings",{hidden:!0}).allowExcessArguments(!1).description("Apply" | R49 |
| `sandbox` | subcommand | chunk-sk23fbq3.js: "let Oo=s.command("sandbox",{hidden:!0});" | R48 |
| `sandbox install` | subcommand | chunk-sk23fbq3.js: "Oo.command("install").description('Install the Windows sandbox user and network" | R48 |
| `sandbox status` | subcommand | chunk-sk23fbq3.js: "Oo.command("status").description("Print the effective sandbox posture" | R48 |
| `sandbox uninstall` | subcommand | chunk-sk23fbq3.js: "Oo.command("uninstall").description("Remove the Windows sandbox accoun" | R48 |
| `/auto-mode-setup` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"auto-mode-setup",supportsNonInteractive:!0,description:"Teach" | R32 |
| `/diff` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"diff",i" | R44 |
| `/plan` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"plan",d" | R26 |
| `/sandbox` | slash-command | chunk-apeq4vjx.js: "name:"sandbox",get description(){let e=Oe.isSandboxingEnable" | R47 |
| `askUserQuestionTimeout` | setting-key | chunk-w5hzhzjk.js: "askUserQuestionTimeout:()=>B(["60s","5m","10m","never"]).optional().ca" | R20 |
| `bashEditDiffEnabled` | setting-key | chunk-w5hzhzjk.js: "bashEditDiffEnabled:()=>M().optional().describe("Whether the Bash tool" | R6 |
| `bashOutputMaxChars` | setting-key | chunk-w5hzhzjk.js: "bashOutputMaxChars:()=>T().int().positive().optional().catch(void 0).d" | R3 |
| `dialogExpiry` | setting-key | chunk-w5hzhzjk.js: "dialogExpiry:()=>B(["60s","5m","10m","never"]).optional().catch(void 0" | R43 |
| `disableAutoMode` | setting-key | chunk-w5hzhzjk.js: "disableAutoMode:()=>B(["disable"]).optional().describe("Disable auto m" | R32 |
| `disableWindowsBashCommandSplit` | setting-key | chunk-w5hzhzjk.js: "disableWindowsBashCommandSplit:()=>M().optional().describe("Windows on" | R5 |
| `fileCheckpointingEnabled` | setting-key | chunk-w5hzhzjk.js: "fileCheckpointingEnabled:()=>M().optional().describe("Snapshot files b" | R45 |
| `permissionModes` | setting-key | chunk-w5hzhzjk.js: "permissionModes:()=>cv.filter((e)=>!Tj.includes(e))},deepLink:{buildGa" | R32 |
| `permissions.defaultMode` | setting-key | chunk-w5hzhzjk.js: ",defaultMode:iu(aE,B([...Tj,...uo(e)])).optional().describe("Default perm" | R29 |
| `permissions.denyInsteadOfPrompting` | setting-key | chunk-w5hzhzjk.js: ",denyInsteadOfPrompting:M().optional().describe("Never wait for a person to answer a" | R29 |
| `permissions.disableAutoMode` | setting-key | chunk-w5hzhzjk.js: ",disableAutoMode:()=>B(["disable"]).optional().describe("Disable auto mode"),remoteTools:()=>u({allowUnattende" | R32 |
| `permissions.disableBypassPermissionsMode` | setting-key | chunk-w5hzhzjk.js: ",disableBypassPermissionsMode:B(["disable"]).optional().describe("Disable the ability to b" | R30 |
| `plansDirectory` | setting-key | chunk-w5hzhzjk.js: "plansDirectory:()=>n().optional().describe("Custom directory for plan" | R27 |
| `sandbox` | setting-key | chunk-w5hzhzjk.js: "sandbox:()=>fe(()=>hwn()),...!1,feedbackSurveyRate:()=>T().min(0).max(" | R46 |
| `sandbox.allowAppleEvents` | setting-key | chunk-w5hzhzjk.js: "allowAppleEvents:" | R61 |
| `sandbox.allowManagedExcludedCommandsOnly` | setting-key | chunk-w5hzhzjk.js: "allowManagedExcludedCommandsOnly:" | R61 |
| `sandbox.allowNestedUserNamespaces` | setting-key | chunk-w5hzhzjk.js: "allowNestedUserNamespaces:" | R61 |
| `sandbox.allowNewRepositories` | setting-key | changelog 2.1.346: "Added `sandbox.allowNewRepositories` for macOS" | R61 |
| `sandbox.allowUnsandboxedCommands` | setting-key | chunk-w5hzhzjk.js: "allowUnsandboxedCommands:M().optional().describe(`Allow commands to run outside the sandbox" | R61 |
| `sandbox.autoAllowBashIfSandboxed` | setting-key | chunk-w5hzhzjk.js: "autoAllowBashIfSandboxed:M().optional().describe("macOS and Linux/WSL only: approve a Bash command" | R61 |
| `sandbox.bwrapPath` | setting-key | chunk-w5hzhzjk.js: "bwrapPath:" | R61 |
| `sandbox.credentials` | setting-key | chunk-w5hzhzjk.js: "network:$u(),filesystem:Fu(),credentials:Ku()" | R61 |
| `sandbox.credentials.allowPlaintextInject` | setting-key | chunk-w5hzhzjk.js: "allowPlaintextInject:" | R61 |
| `sandbox.credentials.awsPairs` | setting-key | chunk-w5hzhzjk.js: "awsPairs:" | R61 |
| `sandbox.credentials.envVars` | setting-key | chunk-w5hzhzjk.js: "envVars:" | R61 |
| `sandbox.credentials.files` | setting-key | chunk-w5hzhzjk.js: "files:" | R61 |
| `sandbox.credentials.preset` | setting-key | strings 2.1.358: "credentials.preset" | R61 |
| `sandbox.credentials.sigv4` | setting-key | chunk-w5hzhzjk.js: "sigv4:" | R61 |
| `sandbox.enabled` | setting-key | chunk-w5hzhzjk.js: "enabled:M().optional().describe("Run Bash commands inside the sandbox." | R46 |
| `sandbox.enabledPlatforms` | setting-key | chunk-1p5983y6.js: "fe("policySettings")?.sandbox?.enabledPlatforms" | R46 |
| `sandbox.enableWeakerNestedSandbox` | setting-key | chunk-w5hzhzjk.js: "enableWeakerNestedSandbox:" | R61 |
| `sandbox.enableWeakerNetworkIsolation` | setting-key | chunk-w5hzhzjk.js: "enableWeakerNetworkIsolation:" | R61 |
| `sandbox.excludedCommands` | setting-key | chunk-w5hzhzjk.js: "excludedCommands:" | R61 |
| `sandbox.failIfUnavailable` | setting-key | chunk-w5hzhzjk.js: "failIfUnavailable:M().optional().describe("Exit with an error at startup if sandbox.enabled is true" | R46 |
| `sandbox.filesystem` | setting-key | chunk-w5hzhzjk.js: "network:$u(),filesystem:Fu(),credentials:Ku()" | R61 |
| `sandbox.filesystem.allowManagedReadPathsOnly` | setting-key | chunk-w5hzhzjk.js: "allowManagedReadPathsOnly:" | R61 |
| `sandbox.filesystem.allowRead` | setting-key | chunk-w5hzhzjk.js: "allowRead:" | R61 |
| `sandbox.filesystem.allowWrite` | setting-key | chunk-w5hzhzjk.js: "allowWrite:" | R61 |
| `sandbox.filesystem.ask` | setting-key | changelog 2.1.354: "Added `sandbox.filesystem.ask`: paths that sandboxed commands can't open until you allow" | R57 |
| `sandbox.filesystem.denyRead` | setting-key | chunk-w5hzhzjk.js: "denyRead:" | R61 |
| `sandbox.filesystem.denyWrite` | setting-key | chunk-w5hzhzjk.js: "denyWrite:" | R61 |
| `sandbox.filesystem.disabled` | setting-key | chunk-w5hzhzjk.js: "disabled:" | R61 |
| `sandbox.ignoreViolations` | setting-key | chunk-w5hzhzjk.js: "ignoreViolations:" | R61 |
| `sandbox.network` | setting-key | chunk-w5hzhzjk.js: "network:$u(),filesystem:Fu(),credentials:Ku()" | R61 |
| `sandbox.network.allowAllUnixSockets` | setting-key | chunk-w5hzhzjk.js: "allowAllUnixSockets:" | R61 |
| `sandbox.network.allowedDomains` | setting-key | chunk-w5hzhzjk.js: "allowedDomains:" | R61 |
| `sandbox.network.allowLocalBinding` | setting-key | chunk-w5hzhzjk.js: "allowLocalBinding:" | R61 |
| `sandbox.network.allowLocalPorts` | setting-key | strings 2.1.358: "network.allowLocalPorts" | R61 |
| `sandbox.network.allowMachLookup` | setting-key | chunk-w5hzhzjk.js: "allowMachLookup:" | R61 |
| `sandbox.network.allowManagedDomainsOnly` | setting-key | chunk-w5hzhzjk.js: "allowManagedDomainsOnly:" | R61 |
| `sandbox.network.allowUnixSockets` | setting-key | chunk-w5hzhzjk.js: "allowUnixSockets:" | R61 |
| `sandbox.network.deniedDomains` | setting-key | chunk-w5hzhzjk.js: "deniedDomains:" | R61 |
| `sandbox.network.httpProxyPort` | setting-key | chunk-w5hzhzjk.js: "httpProxyPort:" | R61 |
| `sandbox.network.socksProxyPort` | setting-key | chunk-w5hzhzjk.js: "socksProxyPort:" | R61 |
| `sandbox.network.strictAllowlist` | setting-key | chunk-w5hzhzjk.js: "strictAllowlist:" | R61 |
| `sandbox.network.tlsTerminate` | setting-key | chunk-w5hzhzjk.js: "tlsTerminate:" | R61 |
| `sandbox.ripgrep` | setting-key | chunk-w5hzhzjk.js: "ripgrep:" | R61 |
| `sandbox.socatPath` | setting-key | chunk-w5hzhzjk.js: "socatPath:" | R61 |
| `sandbox.windows.backend` | setting-key | chunk-w5hzhzjk.js: "windows:u({backend:B(["sandboxuser","mxc"]).optional().describe(`Windows only" | R61 |
| `showClearContextOnPlanAccept` | setting-key | chunk-w5hzhzjk.js: "showClearContextOnPlanAccept:()=>M().optional().describe('When true, t" | R26 |
| `skipDangerousModePermissionPrompt` | setting-key | chunk-w5hzhzjk.js: "skipDangerousModePermissionPrompt:()=>M().optional().describe("Whether" | R30 |
| `skipWebFetchPreflight` | setting-key | chunk-w5hzhzjk.js: "skipWebFetchPreflight:()=>M().optional().describe("Skip the WebFetch b" | R18 |
| `todoFeatureEnabled` | setting-key | chunk-w5hzhzjk.js: "todoFeatureEnabled:()=>M().optional().describe("Enable the todo / task" | R21 |
| `AI_AGENT` | env-var | chunk-gw03y702.js: "AI_AGENT:()=>Ii" | R5 |
| `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "BASH_DEFAULT_BACKGROUND_TIMEOUT_MS:()=>lN,BASH_MAX_OUTPUT_LE" | R4 |
| `BASH_DEFAULT_TIMEOUT_MS` | env-var | chunk-6bmrh44s.js: "BASH_DEFAULT_TIMEOUT_MS","BASH_MAX_OUTPUT_LENGTH","BASH_MAX_" | R2 |
| `BASH_MAX_OUTPUT_LENGTH` | env-var | chunk-gw03y702.js: "BASH_MAX_OUTPUT_LENGTH:()=>PN,CCR_BYOC_RESOURCE_WATCHDOG_TEL" | R3 |
| `BASH_MAX_TIMEOUT_MS` | env-var | chunk-6bmrh44s.js: "BASH_MAX_TIMEOUT_MS","CLAUDE_CODE_MAX_OUTPUT_TOKENS","MAX_MC" | R2 |
| `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR:()=>bi,CLAUDE_BG_AU" | R5 |
| `CLAUDE_CODE_ACT_DONT_REDERIVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ACT_DONT_REDERIVE:()=>Pn" | R56 |
| `CLAUDE_CODE_ADDITIONAL_PROTECTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ADDITIONAL_PROTECTION:()=>mi" | R56 |
| `CLAUDE_CODE_AUTO_MODE_EXTERNAL_PERMISSIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_EXTERNAL_PERMISSIONS:()=>Fi,CLAUDE_COD" | R32 |
| `CLAUDE_CODE_AUTO_MODE_FULL_CONTEXT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_FULL_CONTEXT:()=>cC,CLAUDE_CODE_AUTO_M" | R32 |
| `CLAUDE_CODE_AUTO_MODE_MODEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_MODEL:()=>bP,CLAUDE_CODE_BG_CLASSIFIER" | R32 |
| `CLAUDE_CODE_AUTO_MODE_SERVER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_SERVER:()=>RC,CLAUDE_CODE_BASALT_COVE:" | R32 |
| `CLAUDE_CODE_AUTO_MODE_TIER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_TIER:()=>di,CLAUDE_CODE_AWAIT_FIRST_ME" | R32 |
| `CLAUDE_CODE_BASH_EDIT_DIFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASH_EDIT_DIFF:()=>fE,CLAUDE_CODE_BASH_OUTPUT_AU" | R6 |
| `CLAUDE_CODE_BASH_OUTPUT_AUDIENCE_NOTE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASH_OUTPUT_AUDIENCE_NOTE:()=>mn,CLAUDE_CODE_BAS" | R3 |
| `CLAUDE_CODE_BASH_SANDBOX_SHOW_INDICATOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASH_SANDBOX_SHOW_INDICATOR:()=>pC,CLAUDE_CODE_B" | R61 |
| `CLAUDE_CODE_BUBBLEWRAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BUBBLEWRAP:()=>UC" | R61 |
| `CLAUDE_CODE_CFC_REFUSED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CFC_REFUSED:()=>ms" | R56 |
| `CLAUDE_CODE_CLASSIFIER_SUMMARY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CLASSIFIER_SUMMARY:()=>vR" | R56 |
| `CLAUDE_CODE_CONTAINER_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CONTAINER_ID:()=>VR" | R61 |
| `CLAUDE_CODE_COWORK_SHELL_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COWORK_SHELL_CHECK:()=>Pr,CLAUDE_CODE_COZY_TEAPOT" | R32 |
| `CLAUDE_CODE_DIFF_COPY_ROOT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DIFF_COPY_ROOT:()=>XR,CLAUDE_CODE_DISABLE_ATTRIBUTION" | R44 |
| `CLAUDE_CODE_DISABLE_DANGEROUS_RM_TIMEOUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_DANGEROUS_RM_TIMEOUT:()=>Te,CLAUDE_CODE_" | R7 |
| `CLAUDE_CODE_DISABLE_DEFERRED_TOOL_RESUME` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_DEFERRED_TOOL_RESUME:()=>oN,CLAUDE_CODE_" | R22 |
| `CLAUDE_CODE_DISABLE_EXPLORE_INHERIT_CAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_EXPLORE_INHERIT_CAP:()=>dP" | R56 |
| `CLAUDE_CODE_DISABLE_EXPORTED_VARIABLE_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_EXPORTED_VARIABLE_PROMPT:()=>Ss" | R8 |
| `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING:()=>Pe,CLAUDE_CODE_DI" | R45 |
| `CLAUDE_CODE_DISABLE_IN_PROCESS_SHELL_READS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_IN_PROCESS_SHELL_READS:()=>As,CLAUDE_COD" | R5 |
| `CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT:()=>ns,CLAUDE_COD" | R7 |
| `CLAUDE_CODE_DISABLE_MOUNTED_DRIVE_RM_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MOUNTED_DRIVE_RM_PROMPT:()=>Ts" | R7 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK:()=>rs,CLA" | R10 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY:()=>Ze,CLAUDE_COD" | R10 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD:()=>es,CLA" | R10 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP:()=>ss,CLAUDE_" | R10 |
| `CLAUDE_CODE_DISABLE_REDIRECT_DENY_RECHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_REDIRECT_DENY_RECHECK:()=>cs" | R8 |
| `CLAUDE_CODE_DISABLE_RESPONSE_COMPARISON` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_RESPONSE_COMPARISON:()=>le" | R56 |
| `CLAUDE_CODE_DISABLE_SHELL_HEAD_START` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_SHELL_HEAD_START:()=>Ds,CLAUDE_CODE_DISA" | R10 |
| `CLAUDE_CODE_DISABLE_SHIP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_SHIP:()=>ce" | R56 |
| `CLAUDE_CODE_DISABLE_SUBSTITUTION_RM_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_SUBSTITUTION_RM_PROMPT:()=>Es" | R7 |
| `CLAUDE_CODE_DISABLE_UNCHECKED_ACTIONS_ERROR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_UNCHECKED_ACTIONS_ERROR:()=>ZR" | R56 |
| `CLAUDE_CODE_DISABLE_WEB_FETCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_WEB_FETCH:()=>Ms,CLAUDE_CODE_DISABLE_WIN" | R18 |
| `CLAUDE_CODE_DISABLE_WINDOWS_SHELL_LAUNCHER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_WINDOWS_SHELL_LAUNCHER:()=>cO,CLAUDE_COD" | R5 |
| `CLAUDE_CODE_DONT_INHERIT_ENV` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DONT_INHERIT_ENV:()=>yi" | R5 |
| `CLAUDE_CODE_DROP_UNAVAILABLE_DEFERRED_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DROP_UNAVAILABLE_DEFERRED_TOOL:()=>qx,CLAUDE_COD" | R22 |
| `CLAUDE_CODE_ENABLE_CFC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_CFC:()=>Gs" | R56 |
| `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING:()=>$s,CLAUDE_CODE" | R45 |
| `CLAUDE_CODE_ENABLE_TODO_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_TODO_TOOLS:()=>_n,CLAUDE_CODE_ENABLE_TOKE" | R21 |
| `CLAUDE_CODE_ENABLE_WRAP_UP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_WRAP_UP:()=>En" | R55 |
| `CLAUDE_CODE_ENDPOINT_SERVES_WEB_SEARCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENDPOINT_SERVES_WEB_SEARCH:()=>Ia,CLAUDE_CODE_FE" | R19 |
| `CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS:()=>Rs,CL" | R30 |
| `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` | env-var | chunk-8wnzpmd9.js: "sqe.CLAUDE_CODE_EXPERIMENTAL_CODE_MODE===void 0&&sqe.CLAUDE_CODE_EXPERIMENTAL_CODE_MODE_RESTART===void 0" | R53 |
| `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS:()=>xM,CLAUDE_CODE_F" | R11 |
| `CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_MESSAGE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_MESSAGE:()=>NM,CLAUD" | R11 |
| `CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_TURN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_TURN:()=>lM,CLAUDE_C" | R11 |
| `CLAUDE_CODE_GIT_BASH_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GIT_BASH_PATH:()=>Pp,CLAUDE_CODE_GIT_CHECK_ONLY_" | R5 |
| `CLAUDE_CODE_GIT_CHECK_ONLY_IN_REPOSITORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GIT_CHECK_ONLY_IN_REPOSITORY:()=>Zi" | R5 |
| `CLAUDE_CODE_GLOB_HIDDEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GLOB_HIDDEN:()=>zC,CLAUDE_CODE_GLOB_NO_IGNORE:()" | R14 |
| `CLAUDE_CODE_GLOB_NO_IGNORE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GLOB_NO_IGNORE:()=>$C,CLAUDE_CODE_GORSE_PLOVER:(" | R14 |
| `CLAUDE_CODE_GLOB_TIMEOUT_SECONDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GLOB_TIMEOUT_SECONDS:()=>GN,CLAUDE_CODE_GOAL_CHE" | R14 |
| `CLAUDE_CODE_HIDE_REPLY_SERVER_NAME` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HIDE_REPLY_SERVER_NAME:()=>Mp" | R56 |
| `CLAUDE_CODE_INLINE_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_INLINE_TOOLS:()=>rD,CLAUDE_CODE_JOYFUL_DOVE:()=>" | R22 |
| `CLAUDE_CODE_LINKED_SPINDLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LINKED_SPINDLE:()=>vE" | R56 |
| `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY:()=>PM,CLAUDE_CODE_MAX_" | R24 |
| `CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION:()=>YN,CLAUDE_CODE_" | R19 |
| `CLAUDE_CODE_PARKED_PERMISSION_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PARKED_PERMISSION_WAIT_MS:()=>Zx,CLAUDE_CODE_PAR" | R43 |
| `CLAUDE_CODE_PEWTER_OWL_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PEWTER_OWL_TOOL:()=>IO,CLAUDE_CODE_PLAN_MODE_REQUIRED:()=>iD" | R52 |
| `CLAUDE_CODE_PLAN_MODE_REQUIRED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAN_MODE_REQUIRED:()=>iD,CLAUDE_CODE_PLUGIN_BIN" | R28 |
| `CLAUDE_CODE_PLAN_V2_AGENT_COUNT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAN_V2_AGENT_COUNT:()=>yN,CLAUDE_CODE_PLAN_V2_E" | R28 |
| `CLAUDE_CODE_PLAN_V2_EXPLORE_AGENT_COUNT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAN_V2_EXPLORE_AGENT_COUNT:()=>vN,CLAUDE_CODE_P" | R28 |
| `CLAUDE_CODE_POWERSHELL_RESPECT_EXECUTION_POLICY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POWERSHELL_RESPECT_EXECUTION_POLICY:()=>SO,CLAUD" | R10 |
| `CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS:()=>wN,CLAUDE_CODE_QUESTIO" | R10 |
| `CLAUDE_CODE_QUESTION_EXTENDED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUESTION_EXTENDED:()=>OU,CLAUDE_CODE_QUESTION_OP" | R20 |
| `CLAUDE_CODE_QUESTION_OPTIONAL_DESCRIPTIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUESTION_OPTIONAL_DESCRIPTIONS:()=>AU,CLAUDE_COD" | R20 |
| `CLAUDE_CODE_RELAUNCH_BYPASS_SWITCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_BYPASS_SWITCH:()=>SU,CLAUDE_CODE_RELAUN" | R30 |
| `CLAUDE_CODE_RELAUNCH_SANDBOX_HOLD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_SANDBOX_HOLD:()=>TU,CLAUDE_CODE_RELAUNC" | R61 |
| `CLAUDE_CODE_RELOAD_LOCAL_NETWORK_RULES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELOAD_LOCAL_NETWORK_RULES:()=>AD" | R61 |
| `CLAUDE_CODE_REPL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REPL:()=>Ux,CLAUDE_CODE_REPORT_REPO_PROVENANCE:(" | R53 |
| `CLAUDE_CODE_REPLY_GATE_POLICY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REPLY_GATE_POLICY:()=>PD" | R56 |
| `CLAUDE_CODE_REPORT_FINDINGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REPORT_FINDINGS:()=>ts" | R56 |
| `CLAUDE_CODE_SANDBOX_LEAVE_DENIES_TO_SRT_WIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SANDBOX_LEAVE_DENIES_TO_SRT_WIN:()=>aD,CLAUDE_CO" | R61 |
| `CLAUDE_CODE_SANDBOX_LEAVE_PARENT_FOLDERS_ALONE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SANDBOX_LEAVE_PARENT_FOLDERS_ALONE:()=>BD,CLAUDE" | R61 |
| `CLAUDE_CODE_SANDBOXED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SANDBOXED:()=>Wx,CLAUDE_CODE_SCRATCHPAD_DIR:()=>" | R62 |
| `CLAUDE_CODE_SCRIPT_CAPS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SCRIPT_CAPS:()=>jN" | R5 |
| `CLAUDE_CODE_SESSION_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_ID:()=>gU" | R5 |
| `CLAUDE_CODE_SHELL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SHELL:()=>ZU,CLAUDE_CODE_SHELL_PREFIX:()=>JU,CLA" | R5 |
| `CLAUDE_CODE_SHELL_PREFIX` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SHELL_PREFIX:()=>JU,CLAUDE_CODE_SHOWN_PLUGINS_DI" | R5 |
| `CLAUDE_CODE_STRICT_INLINE_SHELL_RM_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STRICT_INLINE_SHELL_RM_PROMPT:()=>Ls,CLAUDE_CODE" | R7 |
| `CLAUDE_CODE_SUBPROCESS_ENV_SCRUB` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBPROCESS_ENV_SCRUB:()=>yx" | R5 |
| `CLAUDE_CODE_TODO_REMINDER_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TODO_REMINDER_MODE:()=>Dn,CLAUDE_CODE_TOTAL_TOKE" | R21 |
| `CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE:()=>AN,CLAUDE_CODE_TO" | R9 |
| `CLAUDE_CODE_TOOL_MEMORY_LIMIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOOL_MEMORY_LIMIT:()=>LN,CLAUDE_CODE_TOOL_PICTUR" | R9 |
| `CLAUDE_CODE_TWO_STAGE_CLASSIFIER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TWO_STAGE_CLASSIFIER:()=>XD" | R56 |
| `CLAUDE_CODE_UPFRONT_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_UPFRONT_TOOLS:()=>wl,CLAUDE_CODE_USER_DELEGATED_" | R22 |
| `CLAUDE_CODE_USE_NATIVE_FILE_SEARCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_NATIVE_FILE_SEARCH:()=>jD,CLAUDE_CODE_USE_PO" | R15 |
| `CLAUDE_CODE_USE_POWERSHELL_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_POWERSHELL_TOOL:()=>ZD,CLAUDE_CODE_WEBFETCH_" | R10 |
| `CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS:()=>nl,CLAUDE_CODE_VOICE_" | R42 |
| `CLAUDE_CODE_WEB_FETCH_AGENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEB_FETCH_AGENT:()=>QD,CLAUDE_CODE_WEB_SEARCH_FA" | R18 |
| `CLAUDE_CODE_WEB_SEARCH_FAST_ARG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEB_SEARCH_FAST_ARG:()=>rO,CLAUDE_CODE_WHIMSICAL" | R19 |
| `CLAUDE_CODE_WEB_SEARCH_MODEL` | env-var | changelog 2.1.349: "Added `CLAUDE_CODE_WEB_SEARCH_MODEL` to choose the model that runs web searches" | R19 |
| `CLAUDE_CODE_WEB_SEARCH_REFILLS_PER_HOUR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEB_SEARCH_REFILLS_PER_HOUR:()=>gN,CLAUDE_CODE_W" | R19 |
| `CLAUDE_CODE_WEB_SEARCH_SKIP_SUMMARY` | env-var | strings 2.1.358: "CLAUDE_CODE_WEB_SEARCH_SKIP_SUMMARY" | R19 |
| `CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS:()=>zD,CLAUDE_CODE_WEBFETC" | R18 |
| `CLAUDE_CODE_WEBFETCH_DEADLINE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_DEADLINE_MS:()=>$D,CLAUDE_CODE_WEBFETCH" | R18 |
| `CLAUDE_CODE_WEBFETCH_MCP_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_MCP_TOOL:()=>oO,CLAUDE_CODE_WEBFETCH_SI" | R18 |
| `CLAUDE_CODE_WEBFETCH_SILENCE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_SILENCE_MS:()=>qD,CLAUDE_CODE_WEBFETCH_" | R18 |
| `CLAUDE_CODE_WEBFETCH_USE_CCR_PROXY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_USE_CCR_PROXY:()=>_O,CLAUDE_CODE_WEBSEA" | R18 |
| `CLAUDE_CODE_WEBSEARCH_CITATIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBSEARCH_CITATIONS:()=>EO,CLAUDE_CODE_WEBSEARCH" | R19 |
| `CLAUDE_CODE_WEBSEARCH_USE_CCR_PROXY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBSEARCH_USE_CCR_PROXY:()=>tO,CLAUDE_CODE_WEB_F" | R19 |
| `CLAUDE_ENV_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_ENV_FILE:()=>FI,CLAUDE_FORCE_DISPLAY_SURVEY:()=>IN,CL" | R5 |
| `CLAUDECODE` | env-var | chunk-gw03y702.js: "CLAUDECODE:()=>Pi" | R5 |
| `COMPUTER_USE_SWIFT_NODE_PATH` | env-var | chunk-7pst6nva.js: "vailable on macOS");var hM=Yt(process.env.COMPUTER_USE_SWIFT_NODE_PATH??Fy.resolve(__dirname,"../prebuilds/com" | R56 |
| `DISABLE_BRIEF_MODE_STOP_HOOK` | env-var | chunk-gw03y702.js: "DISABLE_BRIEF_MODE_STOP_HOOK:()=>dO,DISABLE_BUG_COMMAND" | R52 |
| `EMBEDDED_SEARCH_TOOLS` | env-var | chunk-gw03y702.js: "EMBEDDED_SEARCH_TOOLS:()=>xA,ENABLE_BETA_TRACING_DETAILED:()" | R15 |
| `ENABLE_LSP_TOOL` | env-var | chunk-gw03y702.js: "ENABLE_LSP_TOOL:()=>eA,ENABLE_MCP_LARGE_OUTPUT_FILES:()=>sA," | R17 |
| `ENABLE_TOOL_SEARCH` | env-var | chunk-gw03y702.js: "ENABLE_TOOL_SEARCH:()=>RA,FORCE_AUTOUPDATE_PLUGINS:()=>pA,FO" | R22 |
| `HISTFILE` | env-var | chunk-y4p7wvys.js: "{label:"$HISTFILE",format:"posix",resolve:(e)=>{let n=e.histFile?.trim()" | R32 |
| `IS_SANDBOX` | env-var | chunk-gw03y702.js: "IS_SANDBOX:()=>cc,ITERM_SESSION_ID:()=>RT,JAVA_HOME:()=>$L,J" | R62 |
| `SAFEUSER` | env-var | chunk-gw03y702.js: "SAFEUSER:()=>xL" | R61 |
| `SANDBOX_OFFICE_PDF_DIR` | env-var | chunk-gw03y702.js: "SANDBOX_OFFICE_PDF_DIR:()=>ni" | R61 |
| `SANDBOX_OFFICE_PDF_SEND` | env-var | chunk-gw03y702.js: "SANDBOX_OFFICE_PDF_SEND:()=>Ci" | R61 |
| `SANDBOX_RUNTIME` | env-var | chunk-gw03y702.js: "SANDBOX_RUNTIME:()=>Rc,SESSIONNAME:()=>aT,SHELL:()=>YA,SPACE" | R61 |
| `USE_BUILTIN_RIPGREP` | env-var | chunk-gw03y702.js: "USE_BUILTIN_RIPGREP:()=>Sc,UV_THREADPOOL_SIZE:()=>ZL,VERCEL:" | R15 |
| `XDG_DATA_HOME` | env-var | chunk-y4p7wvys.js: "homeDir:s,appData:r.APPDATA,xdgDataHome:r.XDG_DATA_HOME,histFile:r.HISTFILE}" | R32 |
| `AskUserQuestion` | tool | chunk-8a0csnnw.js: "searchHint:"prompt the user with a multiple-choice question"" | R20 |
| `Bash` | tool | chunk-apeq4vjx.js: "searchHint:"execute shell commands",remo" | R1 |
| `DeferredToolPlaceholder` | tool | chunk-mhtjeqr1.js: "cot="DeferredToolPlaceholder",aps="Reserved placeholder" | R22 |
| `Edit` | tool | chunk-apeq4vjx.js: "searchHint:"modify file contents in place"" | R12 |
| `EndConversation` | tool | chunk-1pyk47mw.js: "searchHint:"end the conversation \u2014" | R55 |
| `EnterPlanMode` | tool | chunk-z2aj2yqb.js: "searchHint:"switch to plan mode to design an approach before coding"" | R26 |
| `ExitPlanMode` | tool | chunk-76wwrkmp.js: "searchHint:"present plan for approval and start coding (plan mode only)"" | R26 |
| `GetGoal` | tool | chunk-bj97ebyv.js: "searchHint:"read the current session goal and its last check (get_goal)"" | R55 |
| `GitStatusCheck` | tool | chunk-706v46py.js: "searchHint:"read the git state that auto mode sees"" | R32 |
| `Glob` | tool | chunk-apeq4vjx.js: "searchHint:"find files by name pattern or wildcard"" | R14 |
| `Grep` | tool | chunk-apeq4vjx.js: "searchHint:"search file contents with regex (ripgrep)"" | R15 |
| `LSP` | tool | chunk-706v46py.js: "searchHint:"code intelligence (definitions, references, symbols, hover)"" | R17 |
| `NotebookEdit` | tool | chunk-gdz2eg6a.js: "searchHint:"edit Jupyter notebook cells (.ipynb)"" | R16 |
| `OtherAgentsCheck` | tool | strings 2.1.358: "Only auto mode can run OtherAgentsCheck." | R32 |
| `PauseGoal` | tool | chunk-6maznmcm.js: "searchHint:"pause the session goal when blocked (pause_goal)"" | R55 |
| `PowerShell` | tool | chunk-38kgbnz8.js: "searchHint:"execute Windows PowerShell commands"" | R10 |
| `Read` | tool | chunk-apeq4vjx.js: "searchHint:"read files, images, PDFs, notebooks"" | R11 |
| `REPL` | tool | chunk-ar95wx5w.js: "searchHint:"execute JavaScript with programmatic tool access"" | R53 |
| `ReportFindings` | tool | chunk-706v46py.js: "searchHint:"report code-review findings as a structured list"" | R51 |
| `SendUserFile` | tool | chunk-epp9py4g.js: "searchHint:"deliver files (screenshots, reports, artifacts) to the user"" | R52 |
| `SendUserMessage` | tool | chunk-706v46py.js: "searchHint:"send a message to the user " | R52 |
| `SetGoal` | tool | chunk-40n1g5xq.js: "searchHint:"set a session goal condition, asking the user first (set_goal)"" | R55 |
| `StructuredOutput` | tool | chunk-wvbg23tp.js: "searchHint:"return the final response as structured JSON"" | R50 |
| `TodoWrite` | tool | chunk-706v46py.js: "searchHint:"manage the session task checklist"" | R21 |
| `ToolSearch` | tool | chunk-mhtjeqr1.js: "var Tr="ToolSearch",cot="DeferredToolPla" | R22 |
| `WebFetch` | tool | chunk-apeq4vjx.js: "searchHint:"fetch and extract content from a URL"" | R18 |
| `WebSearch` | tool | chunk-706v46py.js: "searchHint:"search the web for current information"" | R19 |
| `WrapUp` | tool | chunk-706v46py.js: "searchHint:"offer the user a next step when a turn ends"" | R55 |
| `Write` | tool | chunk-apeq4vjx.js: "searchHint:"create or overwrite files",r" | R13 |
| `AskUserQuestion.annotations` | tool-input-key | chunk-8a0csnnw.js: "annotations:Se(),metadata:u({source:n().optional()" | R20 |
| `AskUserQuestion.answers` | tool-input-key | chunk-8a0csnnw.js: "ie=f(()=>({answers:Te(n(),Ae()).optional().describe("User answers collected by the permission component")" | R20 |
| `AskUserQuestion.metadata` | tool-input-key | chunk-8a0csnnw.js: "metadata:u({source:n().optional().describe('Optional identif" | R20 |
| `AskUserQuestion.questions` | tool-input-key | chunk-8a0csnnw.js: "function re(e){return Le({questions:P(e).min(1).max(4)" | R20 |
| `AskUserQuestion.questions.defaultValue` | tool-input-key | chunk-8a0csnnw.js: "defaultValue:T().optional().describe('"number" questions only: the value the control starts at" | R20 |
| `AskUserQuestion.questions.description` | tool-input-key | chunk-8a0csnnw.js: "description:n().optional().describe("Optional single helper line shown under the question.")" | R20 |
| `AskUserQuestion.questions.header` | tool-input-key | chunk-8a0csnnw.js: "header:j().shape.header,kind:B(ge).optional().describe('How" | R20 |
| `AskUserQuestion.questions.kind` | tool-input-key | chunk-8a0csnnw.js: "kind:B(ge).optional().describe('How the user answers." | R20 |
| `AskUserQuestion.questions.max` | tool-input-key | chunk-8a0csnnw.js: "max:T().optional().describe('"number" questions only (required there): highest value.')" | R20 |
| `AskUserQuestion.questions.min` | tool-input-key | chunk-8a0csnnw.js: "min:T().optional().describe('"number" questions only (required there): lowest value.')" | R20 |
| `AskUserQuestion.questions.multiSelect` | tool-input-key | chunk-8a0csnnw.js: "multiSelect:j().shape.multiSelect,placeholder:n().optional()" | R20 |
| `AskUserQuestion.questions.options` | tool-input-key | chunk-8a0csnnw.js: "options:P(ee()).max(4).default(()=>[]).describe(" | R20 |
| `AskUserQuestion.questions.options.description` | tool-input-key | chunk-8a0csnnw.js: "description:n().describe("Explanation of what this option means" | R20 |
| `AskUserQuestion.questions.options.label` | tool-input-key | chunk-8a0csnnw.js: "label:n().describe("The display text for this option that th" | R20 |
| `AskUserQuestion.questions.options.preview` | tool-input-key | chunk-8a0csnnw.js: "preview:n().optional().describe("Optional preview content rendered when this option is focused." | R20 |
| `AskUserQuestion.questions.placeholder` | tool-input-key | chunk-8a0csnnw.js: "placeholder:n().optional().describe('"text" questions only: placeholder for the empty text box.')" | R20 |
| `AskUserQuestion.questions.question` | tool-input-key | chunk-8a0csnnw.js: "question:j().shape.question,header:j().shape.header,kind:B(g" | R20 |
| `AskUserQuestion.questions.step` | tool-input-key | chunk-8a0csnnw.js: "step:T().positive().optional().describe('"number" questions only: increment between values.')" | R20 |
| `AskUserQuestion.questions.unit` | tool-input-key | chunk-8a0csnnw.js: "unit:n().optional().describe('"number" questions only: short unit shown next to the value" | R20 |
| `AskUserQuestion.title` | tool-input-key | chunk-8a0csnnw.js: "xe=f(()=>Le({title:n().optional().describe('Optional single-line heading shown above the questions" | R20 |
| `Bash.command` | tool-input-key | chunk-apeq4vjx.js: "command:n().refine(iH,G9i).describe("The command to execute"" | R1 |
| `Bash.dangerouslyDisableSandbox` | tool-input-key | chunk-apeq4vjx.js: "dangerouslyDisableSandbox:M().optional().describe("Flag to i" | R46 |
| `Bash.description` | tool-input-key | chunk-apeq4vjx.js: "description:n().optional().describe(ytn(" | R1 |
| `Bash.run_in_background` | tool-input-key | chunk-apeq4vjx.js: "run_in_background:q0(M().optional()).describe(nJr()),dangero" | R1 |
| `Bash.timeout` | tool-input-key | chunk-apeq4vjx.js: "timeout:p7(T().optional()).describe(" | R1 |
| `Edit.file_path` | tool-input-key | chunk-apeq4vjx.js: "AUe=f(()=>Le({file_path:n().describe("The absolute path to the file to modify")" | R12 |
| `Edit.new_string` | tool-input-key | chunk-apeq4vjx.js: "new_string:n().describe("The text to replace it with (must be different from old_string)")" | R12 |
| `Edit.old_string` | tool-input-key | chunk-apeq4vjx.js: "old_string:n().describe("The text to replace"),new_string:n(" | R12 |
| `Edit.replace_all` | tool-input-key | chunk-apeq4vjx.js: "replace_all:q0(M()).default(!1).optional().describe("Replace" | R12 |
| `ExitPlanMode.allowedPrompts` | tool-input-key | chunk-76wwrkmp.js: "allowedPrompts:P(de()).optional().describe("Deprecated: no l" | R26 |
| `ExitPlanMode.allowedPrompts.prompt` | tool-input-key | chunk-76wwrkmp.js: "prompt:n().describe('Semantic description of the action, e.g" | R26 |
| `ExitPlanMode.allowedPrompts.tool` | tool-input-key | chunk-76wwrkmp.js: "tool:B(["Bash"]).describe("The tool this prompt applies to")" | R26 |
| `Glob.path` | tool-input-key | chunk-apeq4vjx.js: "path:n().optional().describe('The directory to search in. If" | R14 |
| `Glob.pattern` | tool-input-key | chunk-apeq4vjx.js: "pattern:n().describe("The glob pattern to match files agains" | R14 |
| `Grep.-A` | tool-input-key | chunk-apeq4vjx.js: ""-A":p7(T().optional()).describe('Number of lines to show af" | R15 |
| `Grep.-B` | tool-input-key | chunk-apeq4vjx.js: ""-B":p7(T().optional()).describe('Number of lines to show be" | R15 |
| `Grep.-C` | tool-input-key | chunk-apeq4vjx.js: ""-C":p7(T().optional()).describe("Alias for context."),conte" | R15 |
| `Grep.-i` | tool-input-key | chunk-apeq4vjx.js: ""-i":q0(M().optional()).describe("Case insensitive search (r" | R15 |
| `Grep.-n` | tool-input-key | chunk-apeq4vjx.js: ""-n":q0(M().optional()).describe('Show line numbers in outpu" | R15 |
| `Grep.-o` | tool-input-key | chunk-apeq4vjx.js: ""-o":q0(M().optional()).describe('Print only the matched (no" | R15 |
| `Grep.context` | tool-input-key | chunk-apeq4vjx.js: "context:p7(T().optional()).describe('Number of lines to show" | R15 |
| `Grep.glob` | tool-input-key | chunk-apeq4vjx.js: "glob:n().optional().describe('Glob pattern to filter files (" | R15 |
| `Grep.head_limit` | tool-input-key | chunk-apeq4vjx.js: "head_limit:p7(T().optional()).describe('Limit output to firs" | R15 |
| `Grep.multiline` | tool-input-key | chunk-apeq4vjx.js: "multiline:q0(M().optional()).describe("Enable multiline mode" | R15 |
| `Grep.offset` | tool-input-key | chunk-apeq4vjx.js: "offset:p7(T().optional()).describe('Skip first N lines/entri" | R15 |
| `Grep.output_mode` | tool-input-key | chunk-apeq4vjx.js: "output_mode:B(["content","files_with_matches","count"]).opti" | R15 |
| `Grep.path` | tool-input-key | chunk-apeq4vjx.js: "path:n().optional().describe("File or directory to search in" | R15 |
| `Grep.pattern` | tool-input-key | chunk-apeq4vjx.js: "pattern:n().describe("The regular expression pattern to sear" | R15 |
| `Grep.type` | tool-input-key | chunk-apeq4vjx.js: "type:n().optional().describe("File type to search (rg --type" | R15 |
| `LSP.character` | tool-input-key | chunk-706v46py.js: "character:T().int().positive().describe("The character offse" | R17 |
| `LSP.filePath` | tool-input-key | chunk-706v46py.js: "filePath:n().describe("The absolute or relative path to the file")" | R17 |
| `LSP.line` | tool-input-key | chunk-706v46py.js: "line:T().int().positive().describe("The line number (1-based" | R17 |
| `LSP.operation` | tool-input-key | chunk-706v46py.js: "operation:B(["goToDefinition","findReferences","hover","docu" | R17 |
| `LSP.query` | tool-input-key | chunk-706v46py.js: "query:n().optional().describe("The symbol name or partial na" | R17 |
| `NotebookEdit.cell_id` | tool-input-key | chunk-gdz2eg6a.js: "cell_id:n().optional().describe("The ID of the cell to edit." | R16 |
| `NotebookEdit.cell_type` | tool-input-key | chunk-gdz2eg6a.js: "cell_type:B(["code","markdown"]).optional().describe("The type of the cell (code or markdown)." | R16 |
| `NotebookEdit.edit_mode` | tool-input-key | chunk-gdz2eg6a.js: "edit_mode:B(["replace","insert","delete"]).optional().describe(" | R16 |
| `NotebookEdit.new_source` | tool-input-key | chunk-gdz2eg6a.js: "new_source:n().describe("The new source for the cell")" | R16 |
| `NotebookEdit.notebook_path` | tool-input-key | chunk-gdz2eg6a.js: "Y=f(()=>Le({notebook_path:n().describe("The absolute path to the Jupyter notebook file to edit" | R16 |
| `OtherAgentsCheck.ids` | tool-input-key | sdk-tools.d.ts 2.1.358: "ids: string" | R32 |
| `OtherAgentsCheck.tool_use_id` | tool-input-key | sdk-tools.d.ts 2.1.358: "tool_use_id: string" | R32 |
| `PauseGoal.reason` | tool-input-key | chunk-6maznmcm.js: "reason:n().min(1).max(Wci).describe(" | R55 |
| `PowerShell.command` | tool-input-key | chunk-38kgbnz8.js: "command:n().refine(iH,Go).describe("The PowerShell command t" | R10 |
| `PowerShell.dangerouslyDisableSandbox` | tool-input-key | chunk-38kgbnz8.js: "dangerouslyDisableSandbox:q0(M().optional()).describe("Set t" | R46 |
| `PowerShell.description` | tool-input-key | chunk-38kgbnz8.js: "description:n().optional().describe(Xnd("Clear, concise desc" | R10 |
| `PowerShell.run_in_background` | tool-input-key | chunk-38kgbnz8.js: "run_in_background:q0(M().optional()).describe(nJr()),dangero" | R10 |
| `PowerShell.timeout` | tool-input-key | chunk-38kgbnz8.js: "timeout:p7(T().optional()).describe(" | R10 |
| `Read.allow_large` | tool-input-key | chunk-apeq4vjx.js: "[fUe]:q0(M().optional()).describe("Set to true to read a text file" | R11 |
| `Read.file_path` | tool-input-key | chunk-apeq4vjx.js: "file_path:n().describe("The absolute path to the file to rea" | R11 |
| `Read.limit` | tool-input-key | chunk-apeq4vjx.js: "limit:p7(T().int().positive().optional()).describe("The numb" | R11 |
| `Read.offset` | tool-input-key | chunk-apeq4vjx.js: "offset:p7(T().int().nonnegative().optional()).describe("The" | R11 |
| `Read.pages` | tool-input-key | chunk-apeq4vjx.js: "pages:iu((e)=>typeof e==="string"&&e.trim()===""?void 0:e,n(" | R11 |
| `REPL.code` | tool-input-key | chunk-ar95wx5w.js: "$r=f(()=>Le({code:n().describe("JavaScript code to execute." | R53 |
| `REPL.description` | tool-input-key | chunk-ar95wx5w.js: "description:n().optional().describe('Clear, concise descript" | R53 |
| `REPL.timeout` | tool-input-key | chunk-ar95wx5w.js: "timeout:T().optional().describe("Optional limit on the scrip" | R53 |
| `ReportFindings.findings` | tool-input-key | chunk-mmm8b81t.js: "findings:P(cea()).max(32).describe("Verified findings, most-" | R51 |
| `ReportFindings.findings.category` | tool-input-key | chunk-mmm8b81t.js: "category:n().max(40).optional().describe('Short kebab-case s" | R51 |
| `ReportFindings.findings.failure_scenario` | tool-input-key | chunk-mmm8b81t.js: "failure_scenario:n().describe("Concrete inputs/state \u2192" | R51 |
| `ReportFindings.findings.file` | tool-input-key | chunk-mmm8b81t.js: "file:n().describe("Repo-relative path of the file the findin" | R51 |
| `ReportFindings.findings.line` | tool-input-key | chunk-mmm8b81t.js: "line:T().int().optional().describe("1-indexed line the findi" | R51 |
| `ReportFindings.findings.outcome` | tool-input-key | chunk-mmm8b81t.js: "outcome:B(["fixed","skipped","no_change_needed"]).optional()" | R51 |
| `ReportFindings.findings.severity` | tool-input-key | chunk-mmm8b81t.js: "severity:B(Y$t).optional().describe("Set when the review ins" | R51 |
| `ReportFindings.findings.short_summary` | tool-input-key | chunk-mmm8b81t.js: "short_summary:n().max(60).optional().describe("Compressed la" | R51 |
| `ReportFindings.findings.summary` | tool-input-key | chunk-mmm8b81t.js: "summary:n().describe("Statement of the defect"),short_summar" | R51 |
| `ReportFindings.findings.verdict` | tool-input-key | chunk-mmm8b81t.js: "verdict:B(["CONFIRMED","PLAUSIBLE"]).optional().describe("Se" | R51 |
| `ReportFindings.level` | tool-input-key | chunk-mmm8b81t.js: "level:B(["low","medium","high","xhigh","max"]).optional().de" | R51 |
| `SendUserFile.caption` | tool-input-key | chunk-epp9py4g.js: "caption:n().optional().describe("Optional short caption for the file(s).")" | R52 |
| `SendUserFile.display` | tool-input-key | chunk-epp9py4g.js: "display:B(["render","attach"]).optional().describe("How the client should present the file." | R52 |
| `SendUserFile.files` | tool-input-key | chunk-epp9py4g.js: "var F=f(()=>Le({files:iu((t)=>typeof t==="string"?[t]:t,P(n()).min(1))" | R52 |
| `SendUserFile.status` | tool-input-key | chunk-epp9py4g.js: "status:iu((t)=>t??"normal",B(["normal","proactive"])).descri" | R52 |
| `SendUserMessage.attachments` | tool-input-key | chunk-706v46py.js: "attachments:P(ct([n(),Ui()])).optional().describe("Optional attachments for the user" | R52 |
| `SendUserMessage.message` | tool-input-key | chunk-706v46py.js: "Hi=f(()=>Le({message:n().describe(gr)" | R52 |
| `SendUserMessage.status` | tool-input-key | chunk-706v46py.js: "status:B(["normal","proactive"]).describe("Use 'proactive' when you're surfacing something the user" | R52 |
| `SetGoal.ask_user` | tool-input-key | chunk-40n1g5xq.js: "ask_user:M().optional().describe("Whether to ask the user fo" | R55 |
| `SetGoal.condition` | tool-input-key | chunk-40n1g5xq.js: "condition:n().describe("The condition shown to the user for" | R55 |
| `TodoWrite.todos` | tool-input-key | chunk-706v46py.js: "var la=f(()=>Le({todos:Con().describe("The updated todo list")}))" | R21 |
| `TodoWrite.todos.activeForm` | tool-input-key | chunk-apeq4vjx.js: "activeForm:n().min(1,"Active form cannot be empty")})),Con=f(()=>P(shs()))" | R21 |
| `TodoWrite.todos.content` | tool-input-key | chunk-apeq4vjx.js: "shs=f(()=>u({content:n().min(1,"Content cannot be empty")" | R21 |
| `TodoWrite.todos.status` | tool-input-key | chunk-apeq4vjx.js: "status:rhs(),activeForm:n().min(1,"Active form cannot be empty")" | R21 |
| `ToolSearch.max_results` | tool-input-key | chunk-apeq4vjx.js: "max_results:T().default(5).optional().describe("Maximum numb" | R22 |
| `ToolSearch.query` | tool-input-key | chunk-apeq4vjx.js: "query:n().describe('Query to find deferred tools. Use "selec" | R22 |
| `WebFetch.offset` | tool-input-key | chunk-apeq4vjx.js: "offset:p7(T().int().nonnegative().optional()).describe("Char" | R18 |
| `WebFetch.prompt` | tool-input-key | chunk-apeq4vjx.js: "prompt:n().describe("The prompt to run on the fetched conten" | R18 |
| `WebFetch.url` | tool-input-key | chunk-apeq4vjx.js: "var gno=f(()=>Le({url:n().refine((e)=>e.length<=w7e" | R18 |
| `WebSearch.allowed_domains` | tool-input-key | chunk-706v46py.js: "allowed_domains:P(n()).optional().describe("Only include sea" | R19 |
| `WebSearch.blocked_domains` | tool-input-key | chunk-706v46py.js: "blocked_domains:P(n()).optional().describe("Never include se" | R19 |
| `WebSearch.query` | tool-input-key | chunk-706v46py.js: "Cr=f(()=>Le({query:n().min(2).describe("The search query to use")" | R19 |
| `WrapUp.actions` | tool-input-key | chunk-706v46py.js: "actions:P(ct([u({label:n().describe("A reply button's text." | R55 |
| `WrapUp.ask` | tool-input-key | chunk-706v46py.js: "ask:n().optional().describe("The decision Claude asks of the" | R55 |
| `WrapUp.blocked` | tool-input-key | chunk-706v46py.js: "blocked:M().describe("Whether Claude's work stops here until" | R55 |
| `WrapUp.recap` | tool-input-key | chunk-706v46py.js: "recap:n().describe("Claude's short summary of the turn. Empt" | R55 |
| `Write.content` | tool-input-key | chunk-apeq4vjx.js: "content:n().describe("The content to write to the file")" | R13 |
| `Write.file_path` | tool-input-key | chunk-apeq4vjx.js: "file_path:n().describe("The absolute path to the file to wri" | R13 |
| `Command did not complete within its` | other | chunk-apeq4vjx.js: "Command did not complete within its ${le}s timeout and was m" | R2 |
| `Create file` | other | chunk-9mrg4cy5.js: "verwrite";else if(y===null)D="Create file",b="create";else D="Writ" | R36 |
| `Dangerous rm operation detected` | other | chunk-apeq4vjx.js: "Dangerous rm operation detected: the target is the output of a command substitution" | R7 |
| `Do you want to proceed?` | other | chunk-7efwbsvy.js: ",!Pt.isFitted&&e(o,{children:"Do you want to proceed?"}),po&&e(o,{dimColor:!0," | R35 |
| `Edit notebook` | other | chunk-9mrg4cy5.js: "b!==void 0;return{title:"Edit notebook",subtitle:void 0,questio" | R36 |
| `file-history` | other | chunk-9vzwnp08.js: "g","all session debug logs"],["file-history","all session file edit history"]];for(let[m,p]of l){let" | R45 |
| `hasn't heard from you` | other | chunk-apeq4vjx.js: "seconds",vKi=60,x3o="The user hasn't heard from you in a while. As you conti" | R42 |
| `Monitor command` | other | chunk-7efwbsvy.js: "e would be passed to a shell. Monitor commands cannot safely reference" | R54 |
| `Only this rm was refused, and none of its paths were removed` | other | strings 2.1.358: "Only this rm was refused, and none of its paths were removed" | R7 |
| `Overwrite file` | other | chunk-9mrg4cy5.js: "peof y==="string")T=y,v=!0,D="Overwrite file",b="overwrite";else if(y" | R36 |
| `PowerShell command` | other | chunk-7efwbsvy.js: "itted?0:1,Zn=Uo.isFitted?"Run PowerShell command":Yn?"PowerShell command" | R10 |
| `Read-only command is allowed` | other | chunk-mz6s318q.js: "H7e="Read-only command is allowed"" | R8 |
| `Ready to code?` | other | chunk-7efwbsvy.js: "roll:!1,children:e(Vl,{title:"Ready to code?",subtitle:is?void 0:"Her" | R26 |
| `shell-snapshots` | other | chunk-19h2agpx.js: "gc(rt(),"shell-snapshots")" | R60 |
| `This didn't run, because a hook doubles backslashes.` | other | strings 2.1.358: "This didn't run, because a hook doubles backslashes." | R1 |
| `Waiting for permission` | other | chunk-7efwbsvy.js: "ormat:{keyCase:"lower"}})]}):"Waiting for permission\u2026"})}),Eo[709]=Qt,Eo" | R42 |
| `which is a sensitive file.` | other | chunk-jr8btpsj.js: "which is a sensitive file." | R59 |

## Completeness

Searched, on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F08 takes the 10 root options whose effect is a permission mode, a permission prompt, plan mode or the tool set (spec, "Ownership in this family"), and the 4 options of the `auto-mode` and `sandbox` subcommands that the first command lists.
- `subcommand`: 77 `.command(` lines. F08 takes `auto-mode` with `config`, `critique`, `defaults` and `reset`, `sandbox` with `install`, `status` and `uninstall`, and `edit-sandbox-settings`. `edit-permission-rules` is F09's (spec D3).
- `slash-command`: 101 names. F08 takes `/auto-mode-setup`, `/diff` and `/plan`, and `/sandbox`, whose descriptor puts `name` after other fields and was found by reading `chunk-apeq4vjx.js`. `/permissions` is F09's and `/rewind` F06's (spec D3, D5).
- `keybinding-action`: 178 strings. None is F08's; they are F02's (spec D4).
- `setting-key`: 237 members. F08 takes the 14 members whose description names a built-in tool, a permission mode or dialog, plan mode, checkpoints or the sandbox. `permissionModes` is a member of the auto mode group's descriptor, not a key of the settings file; it is listed under R32. `permissions` and its rule keys are F09's; `defaultShell` and `respondToBashCommands`, which concern the input box's `!` commands, are F02's; `taskOutputMaxChars` is F12's; `lspServers` is F10's (a plugin's language servers).
- `env-var`: 1427 registry names and 390 `process.env` names. F08 takes 88 names: the names of spec D10, read one by one, less the names that went to other families with their tools (the `CLAUDE_CODE_ARTIFACT_*` names to F14, `CLAUDE_CODE_DISABLE_CRON` to F12, `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` to F11, `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` to F05 with `/goal`), plus `CLAUDE_CODE_PEWTER_OWL_TOOL`, which turns SendUserMessage on. The verification of 2026-12-18 ran both searches again and read every name that `rg -e 'SHELL|BASH|POWERSHELL|PERMISSION|PLAN|CHECKPOINT|SANDBOX|DIFF|TOOL|READ|WRITE|EDIT|GLOB|GREP|NOTEBOOK|WEB_?FETCH|WEB_?SEARCH|LSP|TODO|QUESTION|AUTO_MODE|BYPASS|MONITOR|REPL|CODE_MODE|BRIEF|RIPGREP' matches and this list did not hold: 82 names. It added four: `CLAUDE_CODE_COWORK_SHELL_CHECK` (R32), which lets the permission-mode decision answer "ask" for auto mode, `CLAUDE_CODE_DIFF_COPY_ROOT` (R44), the folder of the `ccdiff-` copy a diff is computed in, and `CLAUDE_CODE_BRIEF` and `DISABLE_BRIEF_MODE_STOP_HOOK` (R52), which turn brief mode on and switch off its check that SendUserMessage delivered the reply. As of 2026-12-20, `CLAUDE_CODE_BRIEF` is listed once with `--brief` under f02/R19. R52 consumes that switch. Where the other 78 went is under "Not reached". `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS` are in neither search's output: they were found as text in `chunk-6bmrh44s.js` and are listed because R2 owns them. `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` was found by reading the REPL gate in `chunk-8wnzpmd9.js`. Ticket 41 of f02-terminal-interaction (2026-12-20) moved `HISTFILE` and `XDG_DATA_HOME` from the root exclusion table here: the shell history discovery of `/auto-mode-setup` in `chunk-y4p7wvys.js` reads `$HISTFILE` as a history file and `XDG_DATA_HOME` (else `~/.local/share`) as the folder of the fish and PowerShell history files outside Windows, and `APPDATA` (else `~/AppData/Roaming`) for the PowerShell history on Windows. `APPDATA` is listed once, under f02/R63 (the Alacritty settings path of `/terminal-setup`), which owns it; this use of it is R32's and stays deferred with R32 to the server and web-app phase. The other reads are the same variables and have no row of their own: `HISTFILE` stands in a list of shell variable names in `chunk-10hp9tet.js`, and `XDG_DATA_HOME` in lists of folder variables and in the install folder of the reference's versions (`chunk-ybwc9yfk.js`), which F15 reads after this row.
- `hook-event`: 35 names. None is F08's; they are F10's.
- `tool`: 52 files and 93 definitions. They name 91 distinct tools: SubagentHandback is defined twice, and the line in `chunk-mekvcn1j.js` is a key map, not a tool. F08 takes 26 of them (spec, "Ownership in this family"): the Agent tool, the task tools and the tools of background tasks, scheduling, worktrees, teams and workflows are F12's; the Skill tool is F10's; the tool-server resource and refresh tools are F11's; the tools of the vendor's hosted services, PushNotification and propose_skills are F14's (spec D1, D2, D6). Two tools were added by reading: ToolSearch, which the reference's public tool list in `chunk-p9y6rpay.js` names without a `searchHint`, and the DeferredToolPlaceholder in `chunk-mhtjeqr1.js`. 28 tool rows in all; five of them (EndConversation, WrapUp, SetGoal, GetGoal, PauseGoal) are withdrawn under R55.
- `tool-input-key`: read from the input schema of each F08 tool definition, found through the definition's `inputSchema` getter (for AskUserQuestion both schemas: the plain one and the extended one that `CLAUDE_CODE_QUESTION_EXTENDED` turns on; for TodoWrite the item schema `shs` in `chunk-apeq4vjx.js`, which `chunk-706v46py.js` imports as `Con`), and cross-checked with the `toolDefinitions` that `tests/fixtures/background/subagent-offer-print.json` records (Bash, Edit, Glob, Grep, Read, ReportFindings, ToolSearch and Write agree key for key). Each quote is a fragment of that input schema. 111 keys of 22 tools.
- `message-subtype`: 83 and 5. None is F08's; they are F01's.
- `control-subtype`: 111 and 177. None is F08's; they are F11's.
- `other`: the prompt and dialog titles, the Monitor prompt's wording, the waiting texts, the Bash timeout message and the checkpoint folder name, read in the chunks named in their rows.

The changes up to 2.1.358 were read on 2027-01-01 (product-parity/D50): the 178 changelog entries of this family, the strings of the executable and the tool types.

- New names with a row above: 4 `sandbox` keys, 2 variables, the tool OtherAgentsCheck with its 2 keys, and the texts of the new checks. The nested keys of `sandbox` are listed one by one since then; the 40 of 2.1.337 come from the schema objects `hwn`, `$u`, `Fu` and `Ku` of `chunk-w5hzhzjk.js`. `sandbox.enabledPlatforms` stands in no schema object; it is read from managed settings alone (`chunk-1p5983y6.js`).
- Names of 2.1.337 that the strings of 2.1.358 do not hold: `CLAUDE_CODE_PLAN_V2_AGENT_COUNT` and `CLAUDE_CODE_PLAN_V2_EXPLORE_AGENT_COUNT` (R28), `COMPUTER_USE_SWIFT_NODE_PATH` (R56), `SANDBOX_OFFICE_PDF_DIR` and `SANDBOX_OFFICE_PDF_SEND` (R61). Ticket 14 confirms the two of R28 with a run, and the spec of the sandbox the two of R61.
- Tools that only the types of 2.1.358 have and that are no F08 item: SwitchModel, MarkChapter, NoReplyNeeded, ThreadsReadMessages, ThreadsSendMessage, CodeHost, SavePlugin, McpEvents, read_app_message and `wait` (spec D19).

Not reached:

- The input schema of DeferredToolPlaceholder was not read key by key. The reader found no input key for EnterPlanMode, GetGoal and EndConversation, and StructuredOutput's schema is the one `--json-schema` gives. Read's `allow_large` key is written `[fUe]` in its schema; `chunk-0a6z623j.js` defines `fUe="allow_large"`.
- `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE_RESTART` and `CLAUDE_CODE_ATTACHMENTS_BY_PATH`, which the gates of REPL and SendUserFile read, are not listed: the first marks a relaunch, and the second also changes how attachments are sent; see `research/verification.md`, "Boundary items".
- The gate of each F08 tool was traced in the reference (`research/verification.md`). The env-var names outside the filter of spec D10 and the regular expression above were not read one by one. Names read and left to other families: `CLAUDE_CODE_DISABLE_PERMISSION_PROMPT_NOTIFY_HOOKS` (hooks, F10), `CLAUDE_BG_SESSION_PERMISSION_RULES` (F09), `CLAUDE_CHROME_PERMISSION_MODE` and the `CLAUDE_CODE_REMOTE_TOOLS_*` names (F14), `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` and `CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES` (F05), the advisor tool switches (F04), `CLAUDE_CODE_ENABLE_TASKS`, `CLAUDE_CODE_DISABLE_MCP_TASKS`, `CLAUDE_CODE_COORDINATOR_EXTRA_TOOLS`, `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS` and the worktree names (F12), the `MCP_*` and `CLAUDE_CODE_MCP_*` names (F11), the host diff names `CLAUDE_CODE_HOST_HONORS_DEFAULT_TO_NO_IN_DIFF` and `CLAUDE_CODE_HOST_READS_NO_BASH_EDIT_DIFF` (F13), the `SELF_HOSTED_RUNNER_*` names (F14), `SHELL`, which is read for more than the Bash tool, `CLAUDE_CODE_REPORT_FINDINGS` (how a review sub-agent is launched, F12), `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP` (background shells, F12), `CLAUDE_CODE_BRIEF_UPLOAD` (how attachments are uploaded, with `CLAUDE_CODE_ATTACHMENTS_BY_PATH`), `CLAUDE_CODE_TOOL_PICTURE_SERVERS`, `CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT`, `CLAUDE_CODE_TERMINAL_MCP_TOOLS` and `CLAUDE_CODE_EVAL_MOCKED_TOOLS` (tool-server tools, F11), `CLAUDE_CODE_TRANSCRIPT_SLIM_TOOL_RESULTS` (F06), `SLASH_COMMAND_TOOL_CHAR_BUDGET` (F03), `OTEL_LOG_TOOL_CONTENT` and `OTEL_LOG_TOOL_DETAILS` (with the other `OTEL_*` names, F04), `CCR_CHECKPOINT_URL`, `SANDBOX_OFFICE_PDF_DIR`, `SANDBOX_OFFICE_PDF_SEND`, `CLAUDE_RUNNER_HOST_DISABLES_AUTO_MODE` and `ULTRAPLAN_PROMPT_FILE` (remote and runner hosts, F14), `CLAUDE_CODE_COWORK_GUEST_WRITES_CONFIG` and `CONTAINER_SANDBOX_MOUNT_POINT` (host and container detection, F13 and F15), and the names whose match is a coincidence of letters, which belong to the families of their subjects: `CLAUDE_AX_REWRITE_HELD_ANNOUNCEMENT`, `CLAUDE_AX_SCREEN_READER`, `CLAUDE_AX_SCREEN_READER_FROM_EDITOR`, `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE`, `CLAUDE_CODE_DISABLE_TRANSCRIPT_READ_AHEAD`, `CLAUDE_CODE_EDITOR_CODELIVERY`, `CLAUDE_CODE_HIDE_REPLY_SERVER_NAME`, `CLAUDE_CODE_HOOKS_SAME_THREAD`, `CLAUDE_CODE_MAIN_REPLY_HOLD_MS`, `CLAUDE_CODE_MODEL_CAPABILITIES`, `CLAUDE_CODE_MODEL_CATALOG`, `CLAUDE_CODE_MODEL_CATALOG_URL`, `CLAUDE_CODE_MODEL_NOBODY_CHOSE`, `CLAUDE_CODE_PERFETTO_WRITE_INTERVAL_S`, `CLAUDE_CODE_PLAIN_DELTA_DIRECT_WRITE`, `CLAUDE_CODE_REPLY_GATE_POLICY`, `CLAUDE_CODE_SDK_READS_SESSION_STATE`, `CLAUDE_CODE_SDK_READS_STARTUP_MARKS`, `CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS`, `CLAUDE_CODE_THREAD_CPU_ONE_IN`, `CLAUDE_CODE_UNWATCHED_REPLY_HOLD_MS`, `CLAUDE_RUNNER_REPORT_READY_IDLE`, `EDITOR`, `GIT_CONFIG_GLOBAL`, `INK_SCREEN_READER`, `JAVA_TOOL_OPTIONS`, `NPM_CONFIG_GLOBALCONFIG`, `REPL_ID`, `REPL_SLUG`, `UV_THREADPOOL_SIZE`.
- The option `--json` of `edit-sandbox-settings` is a `.requiredOption(`, which the option search does not return; it belongs to R49.
- The result texts of every tool, the rule-lint warnings (F09) and the hosted tools' dialogs were not listed one by one.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 38 rows here (1 `subcommand`, 4 `setting-key`, 33 `env-var`) under R5, R8, R29, R30, R32, R46, R48, R55, R56. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
