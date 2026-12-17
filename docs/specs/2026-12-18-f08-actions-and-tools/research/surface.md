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
| `permissionModes` | setting-key | chunk-w5hzhzjk.js: "permissionModes:()=>cv.filter((e)=>!Tj.includes(e))},deepLink:{buildGa" | R29 |
| `plansDirectory` | setting-key | chunk-w5hzhzjk.js: "plansDirectory:()=>n().optional().describe("Custom directory for plan" | R27 |
| `sandbox` | setting-key | chunk-w5hzhzjk.js: "sandbox:()=>fe(()=>hwn()),...!1,feedbackSurveyRate:()=>T().min(0).max(" | R46 |
| `showClearContextOnPlanAccept` | setting-key | chunk-w5hzhzjk.js: "showClearContextOnPlanAccept:()=>M().optional().describe('When true, t" | R26 |
| `skipDangerousModePermissionPrompt` | setting-key | chunk-w5hzhzjk.js: "skipDangerousModePermissionPrompt:()=>M().optional().describe("Whether" | R30 |
| `skipWebFetchPreflight` | setting-key | chunk-w5hzhzjk.js: "skipWebFetchPreflight:()=>M().optional().describe("Skip the WebFetch b" | R18 |
| `todoFeatureEnabled` | setting-key | chunk-w5hzhzjk.js: "todoFeatureEnabled:()=>M().optional().describe("Enable the todo / task" | R21 |
| `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "BASH_DEFAULT_BACKGROUND_TIMEOUT_MS:()=>lN,BASH_MAX_OUTPUT_LE" | R4 |
| `BASH_DEFAULT_TIMEOUT_MS` | env-var | chunk-6bmrh44s.js: "BASH_DEFAULT_TIMEOUT_MS","BASH_MAX_OUTPUT_LENGTH","BASH_MAX_" | R2 |
| `BASH_MAX_OUTPUT_LENGTH` | env-var | chunk-gw03y702.js: "BASH_MAX_OUTPUT_LENGTH:()=>PN,CCR_BYOC_RESOURCE_WATCHDOG_TEL" | R3 |
| `BASH_MAX_TIMEOUT_MS` | env-var | chunk-6bmrh44s.js: "BASH_MAX_TIMEOUT_MS","CLAUDE_CODE_MAX_OUTPUT_TOKENS","MAX_MC" | R2 |
| `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR:()=>bi,CLAUDE_BG_AU" | R5 |
| `CLAUDE_CODE_ARTIFACT_ASK_FIRST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_ASK_FIRST:()=>AC,CLAUDE_CODE_ARTIFACT_A" | R67 |
| `CLAUDE_CODE_ARTIFACT_DB_STR_REPLACE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_DB_STR_REPLACE:()=>vn,CLAUDE_CODE_ARTIF" | R67 |
| `CLAUDE_CODE_ARTIFACT_FRESH_READ` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_FRESH_READ:()=>nC,CLAUDE_CODE_ARTIFACT_" | R67 |
| `CLAUDE_CODE_ARTIFACT_MULTI_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_MULTI_FILE:()=>qn,CLAUDE_CODE_ARTIFACT_" | R67 |
| `CLAUDE_CODE_ARTIFACT_OPENING_PREFETCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_OPENING_PREFETCH:()=>CC,CLAUDE_CODE_ART" | R67 |
| `CLAUDE_CODE_ARTIFACT_PUBLISH_EDITS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_PUBLISH_EDITS:()=>tC,CLAUDE_CODE_ARTIFA" | R67 |
| `CLAUDE_CODE_ARTIFACT_REPL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_REPL:()=>Vn,CLAUDE_CODE_ARTIFACT_SHARE:" | R67 |
| `CLAUDE_CODE_ARTIFACT_TOOLSET` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_TOOLSET:()=>EC,CLAUDE_CODE_ARTIFACT_TYP" | R67 |
| `CLAUDE_CODE_AUTO_MODE_EXTERNAL_PERMISSIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_EXTERNAL_PERMISSIONS:()=>Fi,CLAUDE_COD" | R32 |
| `CLAUDE_CODE_AUTO_MODE_FULL_CONTEXT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_FULL_CONTEXT:()=>cC,CLAUDE_CODE_AUTO_M" | R32 |
| `CLAUDE_CODE_AUTO_MODE_MODEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_MODEL:()=>bP,CLAUDE_CODE_BG_CLASSIFIER" | R32 |
| `CLAUDE_CODE_AUTO_MODE_SERVER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_SERVER:()=>RC,CLAUDE_CODE_BASALT_COVE:" | R32 |
| `CLAUDE_CODE_AUTO_MODE_TIER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_MODE_TIER:()=>di,CLAUDE_CODE_AWAIT_FIRST_ME" | R32 |
| `CLAUDE_CODE_BASH_EDIT_DIFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASH_EDIT_DIFF:()=>fE,CLAUDE_CODE_BASH_OUTPUT_AU" | R6 |
| `CLAUDE_CODE_BASH_OUTPUT_AUDIENCE_NOTE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASH_OUTPUT_AUDIENCE_NOTE:()=>mn,CLAUDE_CODE_BAS" | R3 |
| `CLAUDE_CODE_BASH_SANDBOX_SHOW_INDICATOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASH_SANDBOX_SHOW_INDICATOR:()=>pC,CLAUDE_CODE_B" | R46 |
| `CLAUDE_CODE_DISABLE_CRON` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_CRON:()=>Le,CLAUDE_CODE_DISABLE_DANGEROU" | R53 |
| `CLAUDE_CODE_DISABLE_DANGEROUS_RM_TIMEOUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_DANGEROUS_RM_TIMEOUT:()=>Te,CLAUDE_CODE_" | R7 |
| `CLAUDE_CODE_DISABLE_DEFERRED_TOOL_RESUME` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_DEFERRED_TOOL_RESUME:()=>oN,CLAUDE_CODE_" | R22 |
| `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING:()=>Pe,CLAUDE_CODE_DI" | R45 |
| `CLAUDE_CODE_DISABLE_IN_PROCESS_SHELL_READS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_IN_PROCESS_SHELL_READS:()=>As,CLAUDE_COD" | R5 |
| `CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT:()=>ns,CLAUDE_COD" | R7 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK:()=>rs,CLA" | R10 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY:()=>Ze,CLAUDE_COD" | R10 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD:()=>es,CLA" | R10 |
| `CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP:()=>ss,CLAUDE_" | R10 |
| `CLAUDE_CODE_DISABLE_SHELL_HEAD_START` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_SHELL_HEAD_START:()=>Ds,CLAUDE_CODE_DISA" | R5 |
| `CLAUDE_CODE_DISABLE_WEB_FETCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_WEB_FETCH:()=>Ms,CLAUDE_CODE_DISABLE_WIN" | R18 |
| `CLAUDE_CODE_DISABLE_WINDOWS_SHELL_LAUNCHER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_WINDOWS_SHELL_LAUNCHER:()=>cO,CLAUDE_COD" | R5 |
| `CLAUDE_CODE_DROP_UNAVAILABLE_DEFERRED_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DROP_UNAVAILABLE_DEFERRED_TOOL:()=>qx,CLAUDE_COD" | R22 |
| `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS:()=>Qs,CLAUDE_CODE_ENAB" | R64 |
| `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING:()=>$s,CLAUDE_CODE" | R45 |
| `CLAUDE_CODE_ENABLE_TODO_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_TODO_TOOLS:()=>_n,CLAUDE_CODE_ENABLE_TOKE" | R21 |
| `CLAUDE_CODE_ENDPOINT_SERVES_WEB_SEARCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENDPOINT_SERVES_WEB_SEARCH:()=>Ia,CLAUDE_CODE_FE" | R19 |
| `CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS:()=>Rs,CL" | R30 |
| `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS:()=>xM,CLAUDE_CODE_F" | R11 |
| `CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_MESSAGE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_MESSAGE:()=>NM,CLAUD" | R11 |
| `CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_TURN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_TURN:()=>lM,CLAUDE_C" | R11 |
| `CLAUDE_CODE_GIT_BASH_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GIT_BASH_PATH:()=>Pp,CLAUDE_CODE_GIT_CHECK_ONLY_" | R5 |
| `CLAUDE_CODE_GLOB_HIDDEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GLOB_HIDDEN:()=>zC,CLAUDE_CODE_GLOB_NO_IGNORE:()" | R14 |
| `CLAUDE_CODE_GLOB_NO_IGNORE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GLOB_NO_IGNORE:()=>$C,CLAUDE_CODE_GORSE_PLOVER:(" | R14 |
| `CLAUDE_CODE_GLOB_TIMEOUT_SECONDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GLOB_TIMEOUT_SECONDS:()=>GN,CLAUDE_CODE_GOAL_CHE" | R14 |
| `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GOAL_CHECKIN_MINUTES:()=>mN,CLAUDE_CODE_HIDE_REP" | R63 |
| `CLAUDE_CODE_INLINE_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_INLINE_TOOLS:()=>rD,CLAUDE_CODE_JOYFUL_DOVE:()=>" | R22 |
| `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY:()=>PM,CLAUDE_CODE_MAX_" | R24 |
| `CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION:()=>YN,CLAUDE_CODE_" | R19 |
| `CLAUDE_CODE_PARKED_PERMISSION_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PARKED_PERMISSION_WAIT_MS:()=>Zx,CLAUDE_CODE_PAR" | R43 |
| `CLAUDE_CODE_PLAN_MODE_REQUIRED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAN_MODE_REQUIRED:()=>iD,CLAUDE_CODE_PLUGIN_BIN" | R28 |
| `CLAUDE_CODE_PLAN_V2_AGENT_COUNT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAN_V2_AGENT_COUNT:()=>yN,CLAUDE_CODE_PLAN_V2_E" | R28 |
| `CLAUDE_CODE_PLAN_V2_EXPLORE_AGENT_COUNT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAN_V2_EXPLORE_AGENT_COUNT:()=>vN,CLAUDE_CODE_P" | R28 |
| `CLAUDE_CODE_POWERSHELL_RESPECT_EXECUTION_POLICY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POWERSHELL_RESPECT_EXECUTION_POLICY:()=>SO,CLAUD" | R10 |
| `CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS:()=>wN,CLAUDE_CODE_QUESTIO" | R10 |
| `CLAUDE_CODE_QUESTION_EXTENDED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUESTION_EXTENDED:()=>OU,CLAUDE_CODE_QUESTION_OP" | R20 |
| `CLAUDE_CODE_QUESTION_OPTIONAL_DESCRIPTIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUESTION_OPTIONAL_DESCRIPTIONS:()=>AU,CLAUDE_COD" | R20 |
| `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUESTION_PREVIEW_FORMAT:()=>DU,CLAUDE_CODE_RELAU" | R20 |
| `CLAUDE_CODE_RELAUNCH_BYPASS_SWITCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_BYPASS_SWITCH:()=>SU,CLAUDE_CODE_RELAUN" | R30 |
| `CLAUDE_CODE_RELAUNCH_SANDBOX_HOLD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_SANDBOX_HOLD:()=>TU,CLAUDE_CODE_RELAUNC" | R46 |
| `CLAUDE_CODE_REPL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REPL:()=>Ux,CLAUDE_CODE_REPORT_REPO_PROVENANCE:(" | R62 |
| `CLAUDE_CODE_SANDBOX_LEAVE_DENIES_TO_SRT_WIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SANDBOX_LEAVE_DENIES_TO_SRT_WIN:()=>aD,CLAUDE_CO" | R46 |
| `CLAUDE_CODE_SANDBOX_LEAVE_PARENT_FOLDERS_ALONE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SANDBOX_LEAVE_PARENT_FOLDERS_ALONE:()=>BD,CLAUDE" | R46 |
| `CLAUDE_CODE_SANDBOXED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SANDBOXED:()=>Wx,CLAUDE_CODE_SCRATCHPAD_DIR:()=>" | R46 |
| `CLAUDE_CODE_SHELL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SHELL:()=>ZU,CLAUDE_CODE_SHELL_PREFIX:()=>JU,CLA" | R5 |
| `CLAUDE_CODE_SHELL_PREFIX` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SHELL_PREFIX:()=>JU,CLAUDE_CODE_SHOWN_PLUGINS_DI" | R5 |
| `CLAUDE_CODE_STRICT_INLINE_SHELL_RM_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STRICT_INLINE_SHELL_RM_PROMPT:()=>Ls,CLAUDE_CODE" | R7 |
| `CLAUDE_CODE_TODO_REMINDER_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TODO_REMINDER_MODE:()=>Dn,CLAUDE_CODE_TOTAL_TOKE" | R21 |
| `CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE:()=>AN,CLAUDE_CODE_TO" | R9 |
| `CLAUDE_CODE_TOOL_MEMORY_LIMIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOOL_MEMORY_LIMIT:()=>LN,CLAUDE_CODE_TOOL_PICTUR" | R9 |
| `CLAUDE_CODE_UPFRONT_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_UPFRONT_TOOLS:()=>wl,CLAUDE_CODE_USER_DELEGATED_" | R22 |
| `CLAUDE_CODE_USE_NATIVE_FILE_SEARCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_NATIVE_FILE_SEARCH:()=>jD,CLAUDE_CODE_USE_PO" | R15 |
| `CLAUDE_CODE_USE_POWERSHELL_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_POWERSHELL_TOOL:()=>ZD,CLAUDE_CODE_WEBFETCH_" | R10 |
| `CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS:()=>nl,CLAUDE_CODE_VOICE_" | R42 |
| `CLAUDE_CODE_WEB_FETCH_AGENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEB_FETCH_AGENT:()=>QD,CLAUDE_CODE_WEB_SEARCH_FA" | R18 |
| `CLAUDE_CODE_WEB_SEARCH_FAST_ARG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEB_SEARCH_FAST_ARG:()=>rO,CLAUDE_CODE_WHIMSICAL" | R19 |
| `CLAUDE_CODE_WEB_SEARCH_REFILLS_PER_HOUR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEB_SEARCH_REFILLS_PER_HOUR:()=>gN,CLAUDE_CODE_W" | R19 |
| `CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS:()=>zD,CLAUDE_CODE_WEBFETC" | R18 |
| `CLAUDE_CODE_WEBFETCH_DEADLINE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_DEADLINE_MS:()=>$D,CLAUDE_CODE_WEBFETCH" | R18 |
| `CLAUDE_CODE_WEBFETCH_MCP_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_MCP_TOOL:()=>oO,CLAUDE_CODE_WEBFETCH_SI" | R18 |
| `CLAUDE_CODE_WEBFETCH_SILENCE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_SILENCE_MS:()=>qD,CLAUDE_CODE_WEBFETCH_" | R18 |
| `CLAUDE_CODE_WEBFETCH_USE_CCR_PROXY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBFETCH_USE_CCR_PROXY:()=>_O,CLAUDE_CODE_WEBSEA" | R18 |
| `CLAUDE_CODE_WEBSEARCH_CITATIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBSEARCH_CITATIONS:()=>EO,CLAUDE_CODE_WEBSEARCH" | R19 |
| `CLAUDE_CODE_WEBSEARCH_USE_CCR_PROXY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBSEARCH_USE_CCR_PROXY:()=>tO,CLAUDE_CODE_WEB_F" | R19 |
| `CLAUDE_ENV_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_ENV_FILE:()=>FI,CLAUDE_FORCE_DISPLAY_SURVEY:()=>IN,CL" | R5 |
| `EMBEDDED_SEARCH_TOOLS` | env-var | chunk-gw03y702.js: "EMBEDDED_SEARCH_TOOLS:()=>xA,ENABLE_BETA_TRACING_DETAILED:()" | R15 |
| `ENABLE_LSP_TOOL` | env-var | chunk-gw03y702.js: "ENABLE_LSP_TOOL:()=>eA,ENABLE_MCP_LARGE_OUTPUT_FILES:()=>sA," | R17 |
| `ENABLE_TOOL_SEARCH` | env-var | chunk-gw03y702.js: "ENABLE_TOOL_SEARCH:()=>RA,FORCE_AUTOUPDATE_PLUGINS:()=>pA,FO" | R22 |
| `IS_SANDBOX` | env-var | chunk-gw03y702.js: "IS_SANDBOX:()=>cc,ITERM_SESSION_ID:()=>RT,JAVA_HOME:()=>$L,J" | R46 |
| `SANDBOX_RUNTIME` | env-var | chunk-gw03y702.js: "SANDBOX_RUNTIME:()=>Rc,SESSIONNAME:()=>aT,SHELL:()=>YA,SPACE" | R46 |
| `USE_BUILTIN_RIPGREP` | env-var | chunk-gw03y702.js: "USE_BUILTIN_RIPGREP:()=>Sc,UV_THREADPOOL_SIZE:()=>ZL,VERCEL:" | R15 |
| `AppifactRepl` | tool | chunk-d4xh1e67.js: "searchHint:"run appifact SDK JavaScript against an artifact"" | R67 |
| `Artifact` | tool | chunk-yx0ap946.js: "searchHint:"render an HTML file to a claude.ai web page"" | R67 |
| `ArtifactCheck` | tool | chunk-ydcagpg7.js: "qm="ArtifactComments",kc="ArtifactData",DU="ArtifactCheck"" | R67 |
| `ArtifactComments` | tool | chunk-z9depvrm.js: "searchHint:"read and reply to comment threads on a published artifact" | R67 |
| `ArtifactData` | tool | chunk-z9depvrm.js: "searchHint:"read and write a published artifact's shared database"" | R67 |
| `AskUserQuestion` | tool | chunk-8a0csnnw.js: "searchHint:"prompt the user with a multiple-choice question"" | R20 |
| `Bash` | tool | chunk-apeq4vjx.js: "searchHint:"execute shell commands",remo" | R1 |
| `ClaudeDesign` | tool | chunk-gy5ybzep.js: "searchHint:"work with Claude Design (claude.ai/design) projects"" | R67 |
| `CronCreate` | tool | chunk-rz4hgjf2.js: "searchHint:"schedule a recurring or one-shot prompt"" | R53 |
| `CronDelete` | tool | chunk-5pzn55q5.js: "searchHint:"cancel a scheduled cron job"" | R53 |
| `CronList` | tool | chunk-ct7s4x2p.js: "searchHint:"list active cron jobs",backg" | R53 |
| `DeferredToolPlaceholder` | tool | chunk-mhtjeqr1.js: "cot="DeferredToolPlaceholder",aps="Reserved placeholder" | R22 |
| `DesignSync` | tool | chunk-bg76cekt.js: "searchHint:"sync local design system components to a claude.ai/design project"" | R67 |
| `Edit` | tool | chunk-apeq4vjx.js: "searchHint:"modify file contents in place"" | R12 |
| `EndConversation` | tool | chunk-1pyk47mw.js: "searchHint:"end the conversation \u2014" | R60 |
| `EnterPlanMode` | tool | chunk-z2aj2yqb.js: "searchHint:"switch to plan mode to design an approach before coding"" | R26 |
| `EnterWorktree` | tool | chunk-k45ex6ez.js: "var Vb="EnterWorktree",Bxd="bot_protecte" | R55 |
| `ExitPlanMode` | tool | chunk-76wwrkmp.js: "searchHint:"present plan for approval and start coding (plan mode only)"" | R26 |
| `ExitWorktree` | tool | chunk-706v46py.js: "searchHint:"exit a worktree session and return to the original directory"" | R55 |
| `FetchInboxMessage` | tool | chunk-venzgyty.js: "searchHint:"read a relayed inbox message from a linked thread"" | R68 |
| `GetGoal` | tool | chunk-bj97ebyv.js: "searchHint:"read the current session goal and its last check (get_goal)"" | R63 |
| `GitStatusCheck` | tool | chunk-706v46py.js: "searchHint:"read the git state that auto mode sees"" | R32 |
| `Glob` | tool | chunk-apeq4vjx.js: "searchHint:"find files by name pattern or wildcard"" | R14 |
| `Grep` | tool | chunk-apeq4vjx.js: "searchHint:"search file contents with regex (ripgrep)"" | R15 |
| `ListAgents` | tool | chunk-k56wtb0k.js: "searchHint:"list agents you can SendMessage to"" | R57 |
| `ListConnectors` | tool | chunk-ektfr72p.js: "searchHint:"list the user's installed MCP connectors"" | R70 |
| `ListMcpResourcesTool` | tool | chunk-rk6sjbvx.js: "searchHint:"list resources from connected MCP servers"" | R64 |
| `LSP` | tool | chunk-706v46py.js: "searchHint:"code intelligence (definitions, references, symbols, hover)"" | R17 |
| `memory_list` | tool | chunk-706v46py.js: "searchHint:"list the memory stores and the documents in them"" | R66 |
| `memory_read` | tool | chunk-apeq4vjx.js: "searchHint:"read a document from a memory store"" | R66 |
| `memory_write` | tool | chunk-3xbbwbcr.js: "searchHint:"save a document to a memory store"" | R66 |
| `Monitor` | tool | chunk-pttehbb1.js: "searchHint:"watch, monitor, or keep an eye on a process/log/command" | R54 |
| `NotebookEdit` | tool | chunk-gdz2eg6a.js: "searchHint:"edit Jupyter notebook cells (.ipynb)"" | R16 |
| `OfferChromeSetup` | tool | chunk-706v46py.js: "searchHint:"offer the user Claude in Chrome setup for their own browser"" | R71 |
| `PauseGoal` | tool | chunk-6maznmcm.js: "searchHint:"pause the session goal when blocked (pause_goal)"" | R63 |
| `Poll` | tool | chunk-1bpw7cs3.js: "searchHint:"wait for and receive queued harness events"" | R58 |
| `PowerShell` | tool | chunk-38kgbnz8.js: "searchHint:"execute Windows PowerShell commands"" | R10 |
| `Projects` | tool | chunk-pd563078.js: "searchHint:"read and write the session's attached claude.ai project"" | R67 |
| `propose_skills` | tool | chunk-5gpk7yzd.js: "searchHint:"propose skills from recurring procedures for the user to review and save"" | R65 |
| `PublishPlugin` | tool | chunk-qt883htc.js: "searchHint:"publish or share a plugin or mod with the team or organization library"" | R70 |
| `PushNotification` | tool | chunk-wa3pvff1.js: "searchHint:"send a notification to the user via terminal and optionally mobile"" | R59 |
| `Read` | tool | chunk-apeq4vjx.js: "searchHint:"read files, images, PDFs, notebooks"" | R11 |
| `ReadCloudSession` | tool | chunk-706v46py.js: "searchHint:"read a cloud session's report, transcript and status"" | R68 |
| `ReadMcpResourceDirTool` | tool | chunk-rk6sjbvx.js: "searchHint:"list the children of an MCP directory resource"" | R64 |
| `ReadMcpResourceTool` | tool | chunk-rk6sjbvx.js: "searchHint:"read a specific MCP resource by URI"" | R64 |
| `ReadNotifications` | tool | chunk-706v46py.js: "searchHint:"read queued external notifications (webhooks, triggers)"" | R68 |
| `ReadWidgetContext` | tool | chunk-706v46py.js: "searchHint:"read the state an MCP App view shared"" | R64 |
| `RefreshMcpTools` | tool | chunk-706v46py.js: "searchHint:"refresh or re-sync tool lists from connected MCP servers" | R64 |
| `RemoteTrigger` | tool | chunk-x036jae9.js: "searchHint:"manage cloud scheduled tasks (agent routines)" | R68 |
| `REPL` | tool | chunk-ar95wx5w.js: "searchHint:"execute JavaScript with programmatic tool access"" | R62 |
| `ReportFindings` | tool | chunk-706v46py.js: "searchHint:"report code-review findings as a structured list"" | R51 |
| `ScheduleWakeup` | tool | chunk-p9y6rpay.js: ""ScheduleWakeup","SendFeedback","SendMes" | R52 |
| `SearchMcpRegistry` | tool | chunk-yy4gj6ra.js: "searchHint:"discover MCP connectors by keyword"" | R70 |
| `self_hosted_runner_get_pool` | tool | chunk-gv6z86c7.js: "searchHint:"read self-hosted environment aggregates and queue counts"" | R69 |
| `self_hosted_runner_list_runners` | tool | chunk-gv6z86c7.js: "searchHint:"list registered self-hosted runners for an environment"" | R69 |
| `self_hosted_runner_list_secrets` | tool | chunk-gv6z86c7.js: "searchHint:"list self-hosted environment secrets (metadata only)"" | R69 |
| `self_hosted_runner_list_sessions` | tool | chunk-gv6z86c7.js: "searchHint:"list queued/assigned sessions in a self-hosted environment"" | R69 |
| `self_hosted_runner_read_health` | tool | chunk-gv6z86c7.js: "searchHint:"probe local self-hosted runner /healthz endpoint"" | R69 |
| `self_hosted_runner_read_metrics` | tool | chunk-gv6z86c7.js: "searchHint:"read self-hosted runner Prometheus gauges from /metrics"" | R69 |
| `self_hosted_runner_requeue_session` | tool | chunk-gv6z86c7.js: "searchHint:"requeue a stuck self-hosted runner session onto another runner"" | R69 |
| `self_hosted_runner_spawn_local` | tool | chunk-gv6z86c7.js: "searchHint:"start a local self-hosted runner process for try-it-out"" | R69 |
| `self_hosted_runner_tail_log` | tool | chunk-e373c4n5.js: "searchHint:"tail self-hosted runner log file with secret redaction"" | R69 |
| `SendFeedback` | tool | chunk-706v46py.js: "searchHint:"draft product or model-behavior feedback report queue"" | R71 |
| `SendFile` | tool | chunk-n5aqb1g2.js: "searchHint:"send files to another Claude Code session"" | R57 |
| `SendMessage` | tool | chunk-nkgzbsyw.js: "searchHint:"send messages to agent teammates"" | R57 |
| `SendToProject` | tool | chunk-56zj0e8g.js: "searchHint:"send this session to a Claude Project (cloud)"" | R67 |
| `SendToProjectContext` | tool | chunk-56zj0e8g.js: "searchHint:"read what /send-to-project gathered about this folder"" | R67 |
| `SendUserFile` | tool | chunk-epp9py4g.js: "searchHint:"deliver files (screenshots, reports, artifacts) to the user"" | R59 |
| `SendUserMessage` | tool | chunk-706v46py.js: "searchHint:"send a message to the user " | R59 |
| `SetGoal` | tool | chunk-40n1g5xq.js: "searchHint:"set a session goal condition, asking the user first (set_goal)"" | R63 |
| `ShareOnboardingGuide` | tool | chunk-706v46py.js: "searchHint:"upload ONBOARDING.md and get a team share link"" | R71 |
| `ShowOnboardingRolePicker` | tool | chunk-706v46py.js: "searchHint:"show the Cowork onboarding role picker"" | R71 |
| `StructuredOutput` | tool | chunk-wvbg23tp.js: "searchHint:"return the final response as structured JSON"" | R50 |
| `SubagentHandback` | tool | chunk-dy1shxyf.js: "searchHint:"deliver your final report to the agent that spawned you"" | R58 |
| `SuggestConnectors` | tool | chunk-yc83x6z9.js: "searchHint:"resolve MCP connector payloads by directoryUuid"" | R70 |
| `SuggestPluginInstall` | tool | chunk-cdj79em6.js: "searchHint:"render a plugin install card"" | R70 |
| `SuggestSkills` | tool | chunk-cdj79em6.js: "searchHint:"render addable claude.ai skills by keyword"" | R70 |
| `TodoWrite` | tool | chunk-706v46py.js: "searchHint:"manage the session task checklist"" | R21 |
| `ToolSearch` | tool | chunk-mhtjeqr1.js: "var Tr="ToolSearch",cot="DeferredToolPla" | R22 |
| `WaitForMcpServers` | tool | chunk-venw9dpt.js: "var y1="WaitForMcpServers";function MHa(" | R64 |
| `WebFetch` | tool | chunk-apeq4vjx.js: "searchHint:"fetch and extract content from a URL"" | R18 |
| `WebSearch` | tool | chunk-706v46py.js: "searchHint:"search the web for current information"" | R19 |
| `Workflow` | tool | chunk-8d7sd4x9.js: "searchHint:"orchestrate subagents with deterministic JavaScript workflow"" | R56 |
| `WrapUp` | tool | chunk-706v46py.js: "searchHint:"offer the user a next step when a turn ends"" | R61 |
| `Write` | tool | chunk-apeq4vjx.js: "searchHint:"create or overwrite files",r" | R13 |
| `Yield` | tool | chunk-4qvr4kvv.js: "searchHint:"wait for your background work"" | R58 |
| `AskUserQuestion.annotations` | tool-input-key | chunk-8a0csnnw.js: "annotations:ke(),afkTimeoutMs:T().int().positive().optional(" | R20 |
| `AskUserQuestion.answers` | tool-input-key | chunk-8a0csnnw.js: "answers:Te(n(),n()).describe("The answers provided by the us" | R20 |
| `AskUserQuestion.metadata` | tool-input-key | chunk-8a0csnnw.js: "metadata:u({source:n().optional().describe('Optional identif" | R20 |
| `AskUserQuestion.questions` | tool-input-key | chunk-8a0csnnw.js: "questions:Mbt()?e.questions.map((t)=>({...t,kind:"kind"in t&" | R20 |
| `AskUserQuestion.questions.header` | tool-input-key | chunk-8a0csnnw.js: "header:j().shape.header,kind:B(ge).optional().describe('How" | R20 |
| `AskUserQuestion.questions.multiSelect` | tool-input-key | chunk-8a0csnnw.js: "multiSelect:j().shape.multiSelect,placeholder:n().optional()" | R20 |
| `AskUserQuestion.questions.options` | tool-input-key | chunk-8a0csnnw.js: "options:P(ee()).max(4).default(()=>[]).describe(" | R20 |
| `AskUserQuestion.questions.options.description` | tool-input-key | chunk-8a0csnnw.js: "description:n().optional().describe("Optional single helper" | R20 |
| `AskUserQuestion.questions.options.label` | tool-input-key | chunk-8a0csnnw.js: "label:n().describe("The display text for this option that th" | R20 |
| `AskUserQuestion.questions.options.preview` | tool-input-key | chunk-8a0csnnw.js: "preview:n().optional().describe("The preview content of the" | R20 |
| `AskUserQuestion.questions.question` | tool-input-key | chunk-8a0csnnw.js: "question:j().shape.question,header:j().shape.header,kind:B(g" | R20 |
| `Bash.command` | tool-input-key | chunk-apeq4vjx.js: "command:n().refine(iH,G9i).describe("The command to execute"" | R1 |
| `Bash.dangerouslyDisableSandbox` | tool-input-key | chunk-apeq4vjx.js: "dangerouslyDisableSandbox:M().optional().describe("Flag to i" | R1 |
| `Bash.description` | tool-input-key | chunk-apeq4vjx.js: "description:n().optional().describe(ytn(" | R1 |
| `Bash.run_in_background` | tool-input-key | chunk-apeq4vjx.js: "run_in_background:q0(M().optional()).describe(nJr()),dangero" | R1 |
| `Bash.timeout` | tool-input-key | chunk-apeq4vjx.js: "timeout:p7(T().optional()).describe(" | R1 |
| `CronCreate.cron` | tool-input-key | chunk-rz4hgjf2.js: "cron:n().describe('Standard 5-field cron expression in local" | R53 |
| `CronCreate.durable` | tool-input-key | chunk-rz4hgjf2.js: "durable:M().optional(),nextFireAt:T().optional().describe(Av" | R53 |
| `CronCreate.prompt` | tool-input-key | chunk-rz4hgjf2.js: "prompt:n()})).optional().describe("Other session-only one-sh" | R53 |
| `CronCreate.recurring` | tool-input-key | chunk-rz4hgjf2.js: "recurring:M(),durable:M().optional(),nextFireAt:T().optional" | R53 |
| `CronDelete.id` | tool-input-key | chunk-5pzn55q5.js: "id:n(),endedLoopWakeup:x(!0).optional()})),y=Dn({registryToo" | R53 |
| `Edit.file_path` | tool-input-key | chunk-apeq4vjx.js: "file_path:n().describe("The absolute path to the file to rea" | R12 |
| `Edit.new_string` | tool-input-key | chunk-apeq4vjx.js: "new_string:Hzt(te.new_string)})}:hsi(U);return{replace_all:Q" | R12 |
| `Edit.old_string` | tool-input-key | chunk-apeq4vjx.js: "old_string:n().describe("The text to replace"),new_string:n(" | R12 |
| `Edit.replace_all` | tool-input-key | chunk-apeq4vjx.js: "replace_all:q0(M()).default(!1).optional().describe("Replace" | R12 |
| `ExitPlanMode.allowedPrompts` | tool-input-key | chunk-76wwrkmp.js: "allowedPrompts:P(de()).optional().describe("Deprecated: no l" | R26 |
| `ExitPlanMode.allowedPrompts.prompt` | tool-input-key | chunk-76wwrkmp.js: "prompt:n().describe('Semantic description of the action, e.g" | R26 |
| `ExitPlanMode.allowedPrompts.tool` | tool-input-key | chunk-76wwrkmp.js: "tool:B(["Bash"]).describe("The tool this prompt applies to")" | R26 |
| `ExitWorktree.action` | tool-input-key | chunk-706v46py.js: "action:B(["keep","remove"]),originalCwd:n(),worktreePath:n()" | R55 |
| `ExitWorktree.discard_changes` | tool-input-key | chunk-706v46py.js: "discard_changes:M().optional().describe('Required true when" | R55 |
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
| `ListAgents.channel` | tool-input-key | chunk-k56wtb0k.js: "channel:n().max(256).optional().describe("Not available in t" | R57 |
| `ListAgents.cursor` | tool-input-key | chunk-k56wtb0k.js: "cursor:n().max(256).optional().describe("The cursor the last" | R57 |
| `ListAgents.q` | tool-input-key | chunk-k56wtb0k.js: "q:n().max(256).optional().describe("Not available in this bu" | R57 |
| `ListMcpResourcesTool.server` | tool-input-key | chunk-rk6sjbvx.js: "server:W("",R)}))}function W(e,r){return typeof r==="string"" | R64 |
| `LSP.character` | tool-input-key | chunk-706v46py.js: "character:T().int().positive().describe("The character offse" | R17 |
| `LSP.filePath` | tool-input-key | chunk-706v46py.js: "filePath:n().describe("The file path the operation was perfo" | R17 |
| `LSP.line` | tool-input-key | chunk-706v46py.js: "line:T().int().positive().describe("The line number (1-based" | R17 |
| `LSP.operation` | tool-input-key | chunk-706v46py.js: "operation:B(["goToDefinition","findReferences","hover","docu" | R17 |
| `LSP.query` | tool-input-key | chunk-706v46py.js: "query:n().optional().describe("The symbol name or partial na" | R17 |
| `Monitor.allowed_domains` | tool-input-key | chunk-pttehbb1.js: "allowed_domains applies only to a command monitor";function" | R54 |
| `Monitor.command` | tool-input-key | chunk-pttehbb1.js: "command:te().describe(ee)})});function $e(){if(!K())return;l" | R54 |
| `Monitor.description` | tool-input-key | chunk-pttehbb1.js: "description:n().describe(oe),timeout_ms:T().min(1000).max(bJ" | R54 |
| `Monitor.persistent` | tool-input-key | chunk-pttehbb1.js: "persistent:M().optional().describe("No timeout \u2014 runs u" | R54 |
| `Monitor.timeout_ms` | tool-input-key | chunk-pttehbb1.js: "timeout_ms:T().min(1000).max(bJo," | R54 |
| `Monitor.ws` | tool-input-key | chunk-pttehbb1.js: "ws:Te().optional()}}var Re=f(()=>Le({..._e(),...le()}).refin" | R54 |
| `NotebookEdit.cell_id` | tool-input-key | chunk-gdz2eg6a.js: "cell_id:n().optional().describe("The ID of the cell that was" | R16 |
| `NotebookEdit.cell_type` | tool-input-key | chunk-gdz2eg6a.js: "cell_type:B(["code","markdown"]).describe("The type of the c" | R16 |
| `NotebookEdit.edit_mode` | tool-input-key | chunk-gdz2eg6a.js: "edit_mode:n().describe("The edit mode that was used"),error:" | R16 |
| `NotebookEdit.new_source` | tool-input-key | chunk-gdz2eg6a.js: "new_source:String(r.new_source??""),edit_mode:String(r.edit_" | R16 |
| `NotebookEdit.notebook_path` | tool-input-key | chunk-gdz2eg6a.js: "notebook_path:n().describe("The path to the notebook file")," | R16 |
| `PauseGoal.reason` | tool-input-key | chunk-6maznmcm.js: "reason:n().min(1).max(Wci).describe(" | R63 |
| `PowerShell.command` | tool-input-key | chunk-38kgbnz8.js: "command:n().refine(iH,Go).describe("The PowerShell command t" | R10 |
| `PowerShell.dangerouslyDisableSandbox` | tool-input-key | chunk-38kgbnz8.js: "dangerouslyDisableSandbox:q0(M().optional()).describe("Set t" | R10 |
| `PowerShell.description` | tool-input-key | chunk-38kgbnz8.js: "description:n().optional().describe(Xnd("Clear, concise desc" | R10 |
| `PowerShell.run_in_background` | tool-input-key | chunk-38kgbnz8.js: "run_in_background:q0(M().optional()).describe(nJr()),dangero" | R10 |
| `PowerShell.timeout` | tool-input-key | chunk-38kgbnz8.js: "timeout:p7(T().optional()).describe(" | R10 |
| `propose_skills.proposals` | tool-input-key | chunk-5gpk7yzd.js: "proposals:P(u({name:n().min(1).describe('kebab-case skill sl" | R65 |
| `PushNotification.message` | tool-input-key | chunk-wa3pvff1.js: "message:n(),pushSent:M().optional(),localSent:M().optional()" | R59 |
| `PushNotification.status` | tool-input-key | chunk-wa3pvff1.js: "status:x("proactive").optional()})),E=f(()=>u({message:n(),p" | R59 |
| `Read.allow_large` | tool-input-key | chunk-apeq4vjx.js: "allow_large:!0},reads_own_output:GEe(s,ye.session)}),te)m2o(" | R11 |
| `Read.file_path` | tool-input-key | chunk-apeq4vjx.js: "file_path:n().describe("The absolute path to the file to rea" | R11 |
| `Read.limit` | tool-input-key | chunk-apeq4vjx.js: "limit:p7(T().int().positive().optional()).describe("The numb" | R11 |
| `Read.offset` | tool-input-key | chunk-apeq4vjx.js: "offset:p7(T().int().nonnegative().optional()).describe("The" | R11 |
| `Read.pages` | tool-input-key | chunk-apeq4vjx.js: "pages:iu((e)=>typeof e==="string"&&e.trim()===""?void 0:e,n(" | R11 |
| `ReadMcpResourceDirTool.server` | tool-input-key | chunk-rk6sjbvx.js: "server:n().describe("The MCP server name"),uri:n().describe(" | R64 |
| `ReadMcpResourceDirTool.uri` | tool-input-key | chunk-rk6sjbvx.js: "uri:n().describe("Child resource URI"),name:n().describe("Ch" | R64 |
| `ReadMcpResourceTool.server` | tool-input-key | chunk-rk6sjbvx.js: "server:n().describe("The MCP server name"),uri:n().describe(" | R64 |
| `ReadMcpResourceTool.uri` | tool-input-key | chunk-rk6sjbvx.js: "uri:n().describe("Resource URI"),mimeType:n().optional().des" | R64 |
| `ReadWidgetContext.widget_id` | tool-input-key | chunk-706v46py.js: "widget_id:n().optional().describe("A widget_id as a reminder" | R64 |
| `RefreshMcpTools.server` | tool-input-key | chunk-706v46py.js: "server:n().describe("Server name"),status:B(["refreshed","er" | R64 |
| `REPL.code` | tool-input-key | chunk-ar95wx5w.js: "code:n().describe("The code that was executed"),result:ce()." | R62 |
| `REPL.description` | tool-input-key | chunk-ar95wx5w.js: "description:n().optional().describe('Clear, concise descript" | R62 |
| `REPL.timeout` | tool-input-key | chunk-ar95wx5w.js: "timeout:T().optional().describe("Optional limit on the scrip" | R62 |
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
| `ScheduleWakeup.delaySeconds` | tool-input-key | chunk-706v46py.js: "delaySeconds:p7(T()).optional().describe("Seconds from now t" | R52 |
| `ScheduleWakeup.noop` | tool-input-key | chunk-706v46py.js: "noop:M().optional().describe("true = nothing changed (you ch" | R52 |
| `ScheduleWakeup.prompt` | tool-input-key | chunk-706v46py.js: "prompt:n().optional().describe(" | R52 |
| `ScheduleWakeup.reason` | tool-input-key | chunk-706v46py.js: "reason:n().max(200).optional().describe("A short phrase nami" | R52 |
| `ScheduleWakeup.stop` | tool-input-key | chunk-706v46py.js: "stop:M().optional().describe("Set to true to end the dynamic" | R52 |
| `SendFile.files` | tool-input-key | chunk-n5aqb1g2.js: "files:P(u({path:n(),size:T().optional(),sha256:n().optional(" | R57 |
| `SendFile.message` | tool-input-key | chunk-n5aqb1g2.js: "message:_l(" | R57 |
| `SendFile.to` | tool-input-key | chunk-n5aqb1g2.js: "to:n().describe(" | R57 |
| `SendUserFile.caption` | tool-input-key | chunk-epp9py4g.js: "caption:n().optional(),display:B(["render","attach"]).option" | R59 |
| `SendUserFile.display` | tool-input-key | chunk-epp9py4g.js: "display:B(["render","attach"]).optional(),attachments:P(oFr(" | R59 |
| `SendUserFile.files` | tool-input-key | chunk-epp9py4g.js: "files:F().shape.files,display:B(["attach"]).optional().descr" | R59 |
| `SendUserFile.status` | tool-input-key | chunk-epp9py4g.js: "status:iu((t)=>t??"normal",B(["normal","proactive"])).descri" | R59 |
| `SetGoal.ask_user` | tool-input-key | chunk-40n1g5xq.js: "ask_user:M().optional().describe("Whether to ask the user fo" | R63 |
| `SetGoal.condition` | tool-input-key | chunk-40n1g5xq.js: "condition:n().describe("The condition shown to the user for" | R63 |
| `SubagentHandback.message` | tool-input-key | chunk-dy1shxyf.js: "message:n()}));function Gs(e,o){return Dn({registryToolId:"9" | R58 |
| `TodoWrite.todos` | tool-input-key | chunk-706v46py.js: "todos:Con().describe("The updated todo list")})),ua=f(()=>u(" | R21 |
| `TodoWrite.todos.activeForm` | tool-input-key | chunk-706v46py.js: "activeForm:n().optional().describe('Present continuous form" | R21 |
| `TodoWrite.todos.content` | tool-input-key | chunk-706v46py.js: "content:jjs(N)}),Z={type:"web_search_20250305",name:"web_sea" | R21 |
| `TodoWrite.todos.status` | tool-input-key | chunk-706v46py.js: "status:p(I.status),get_count_for_task:k.countBashTaskGet(o)," | R21 |
| `ToolSearch.max_results` | tool-input-key | chunk-apeq4vjx.js: "max_results:T().default(5).optional().describe("Maximum numb" | R22 |
| `ToolSearch.query` | tool-input-key | chunk-apeq4vjx.js: "query:n().describe('Query to find deferred tools. Use "selec" | R22 |
| `WebFetch.offset` | tool-input-key | chunk-apeq4vjx.js: "offset:p7(T().int().nonnegative().optional()).describe("Char" | R18 |
| `WebFetch.prompt` | tool-input-key | chunk-apeq4vjx.js: "prompt:n().describe("The prompt to run on the fetched conten" | R18 |
| `WebFetch.url` | tool-input-key | chunk-apeq4vjx.js: "url:n().describe("The URL that was fetched"),citable:x(!0).o" | R18 |
| `WebSearch.allowed_domains` | tool-input-key | chunk-706v46py.js: "allowed_domains:P(n()).optional().describe("Only include sea" | R19 |
| `WebSearch.blocked_domains` | tool-input-key | chunk-706v46py.js: "blocked_domains:P(n()).optional().describe("Never include se" | R19 |
| `WebSearch.query` | tool-input-key | chunk-706v46py.js: "query:n().describe("The search query that was executed"),res" | R19 |
| `Workflow.args` | tool-input-key | chunk-8d7sd4x9.js: "args:ce().optional().describe("Optional input value exposed" | R56 |
| `Workflow.description` | tool-input-key | chunk-8d7sd4x9.js: "description:n().optional().describe("Ignored \u2014 set the" | R56 |
| `Workflow.name` | tool-input-key | chunk-8d7sd4x9.js: "name:n().refine((e)=>Uk(e)===e,"contains control or invisibl" | R56 |
| `Workflow.resumeFromRunId` | tool-input-key | chunk-8d7sd4x9.js: "resumeFromRunId:n().regex(Vht).optional().describe(" | R56 |
| `Workflow.script` | tool-input-key | chunk-8d7sd4x9.js: "script:n().max(qP).refine(iH,Ae).optional().describe("Self-c" | R56 |
| `Workflow.scriptPath` | tool-input-key | chunk-8d7sd4x9.js: "scriptPath:n().optional().describe("Path to the persisted wo" | R56 |
| `Workflow.title` | tool-input-key | chunk-8d7sd4x9.js: "title:n().optional().describe("Ignored \u2014 set the workfl" | R56 |
| `WrapUp.actions` | tool-input-key | chunk-706v46py.js: "actions:P(ct([u({label:n().describe("A reply button's text." | R61 |
| `WrapUp.ask` | tool-input-key | chunk-706v46py.js: "ask:n().optional().describe("The decision Claude asks of the" | R61 |
| `WrapUp.blocked` | tool-input-key | chunk-706v46py.js: "blocked:M().describe("Whether Claude's work stops here until" | R61 |
| `WrapUp.recap` | tool-input-key | chunk-706v46py.js: "recap:n().describe("Claude's short summary of the turn. Empt" | R61 |
| `Write.content` | tool-input-key | chunk-apeq4vjx.js: "content:n().describe("The content that was written to the fi" | R13 |
| `Write.file_path` | tool-input-key | chunk-apeq4vjx.js: "file_path:n().describe("The absolute path to the file to wri" | R13 |
| `Command did not complete within its` | other | chunk-apeq4vjx.js: "Command did not complete within its ${le}s timeout and was m" | R2 |
| `Create file` | other | chunk-9mrg4cy5.js: "verwrite";else if(y===null)D="Create file",b="create";else D="Writ" | R36 |
| `Do you want to proceed?` | other | chunk-7efwbsvy.js: ",!Pt.isFitted&&e(o,{children:"Do you want to proceed?"}),po&&e(o,{dimColor:!0," | R35 |
| `Edit notebook` | other | chunk-9mrg4cy5.js: "b!==void 0;return{title:"Edit notebook",subtitle:void 0,questio" | R36 |
| `file-history` | other | chunk-9vzwnp08.js: "g","all session debug logs"],["file-history","all session file edit history"]];for(let[m,p]of l){let" | R45 |
| `hasn't heard from you` | other | chunk-apeq4vjx.js: "seconds",vKi=60,x3o="The user hasn't heard from you in a while. As you conti" | R42 |
| `Monitor command` | other | chunk-7efwbsvy.js: "e would be passed to a shell. Monitor commands cannot safely reference" | R54 |
| `Overwrite file` | other | chunk-9mrg4cy5.js: "peof y==="string")T=y,v=!0,D="Overwrite file",b="overwrite";else if(y" | R36 |
| `PowerShell command` | other | chunk-7efwbsvy.js: "itted?0:1,Zn=Uo.isFitted?"Run PowerShell command":Yn?"PowerShell command" | R10 |
| `Ready to code?` | other | chunk-7efwbsvy.js: "roll:!1,children:e(Vl,{title:"Ready to code?",subtitle:is?void 0:"Her" | R26 |
| `Waiting for permission` | other | chunk-7efwbsvy.js: "ormat:{keyCase:"lower"}})]}):"Waiting for permission\u2026"})}),Eo[709]=Qt,Eo" | R42 |

## Completeness

Searched, on 2026-12-18 in `D:\Documents\repo\reference\claude-code-2.1.337\modules\`, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F08 takes the 10 root options whose effect is a permission mode, a permission prompt, plan mode or the tool set (spec, "Ownership in this family"), and the 4 options of the `auto-mode` and `sandbox` subcommands that the first command lists.
- `subcommand`: 77 `.command(` lines. F08 takes `auto-mode` with `config`, `critique`, `defaults` and `reset`, `sandbox` with `install`, `status` and `uninstall`, and `edit-sandbox-settings`. `edit-permission-rules` is F09's (spec D3).
- `slash-command`: 101 names. F08 takes `/auto-mode-setup`, `/diff` and `/plan`, and `/sandbox`, whose descriptor puts `name` after other fields and was found by reading `chunk-apeq4vjx.js`. `/permissions` is F09's and `/rewind` F06's (spec D3, D5).
- `keybinding-action`: 178 strings. None is F08's; they are F02's (spec D4).
- `setting-key`: 237 members. F08 takes the 14 members whose description names a built-in tool, a permission mode or dialog, plan mode, checkpoints or the sandbox. `permissions` and its rule keys are F09's; `defaultShell` and `respondToBashCommands`, which concern the input box's `!` commands, are F02's; `taskOutputMaxChars` is F12's; `lspServers` is F10's (a plugin's language servers).
- `env-var`: 1427 registry names and 390 `process.env` names. F08 takes the 93 names of spec D10, read one by one. `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS` are in neither search's output: they were found as text in `chunk-6bmrh44s.js` and are listed because R2 owns them.
- `hook-event`: 35 names. None is F08's; they are F10's.
- `tool`: 52 files and 93 definitions. They name 91 distinct tools: SubagentHandback is defined twice, and the line in `chunk-mekvcn1j.js` is a key map, not a tool. F08 takes 80 of them; the Agent tool and the task tools (TaskCreate, TaskGet, TaskList, TaskUpdate, TaskStop, GetTask, McpTaskCheck, McpTaskResumePolling, McpTaskShowQuestion) are F12's and the Skill tool is F10's (spec D1). Six tools were added by reading: ToolSearch, ScheduleWakeup, EnterWorktree and WaitForMcpServers, which the reference's public tool list in `chunk-p9y6rpay.js` names without a `searchHint`; the DeferredToolPlaceholder in `chunk-mhtjeqr1.js`; and ArtifactCheck, named beside ArtifactComments and ArtifactData in `chunk-ydcagpg7.js`. 86 tool rows in all.
- `tool-input-key`: read from the input schema of each F08 tool definition in the chunk the `tool` search names, and cross-checked with the `toolDefinitions` that `fixtures/background/subagent-offer-print.json` records (Bash, Edit, Glob, Grep, ListAgents, Read, ReportFindings, ScheduleWakeup, ToolSearch, Workflow and Write agree key for key). 141 keys of 37 tools.
- `message-subtype`: 83 and 5. None is F08's; they are F01's.
- `control-subtype`: 111 and 177. None is F08's; they are F11's.
- `other`: the prompt and dialog titles, the waiting texts, the Bash timeout message and the checkpoint folder name, read in the chunks named in their rows.

Not reached:

- The input schemas of the tools whose rows are deferred (R66 to R71) and of SendMessage, SendUserMessage, EnterWorktree, WaitForMcpServers and DeferredToolPlaceholder were not read key by key. The reader found no input key for EnterPlanMode, CronList, GetGoal, EndConversation, Yield and Poll, and StructuredOutput's schema is the one `--json-schema` gives. The schema reader matched the schema object by its variable name, which minified chunks reuse; where it found another object, the keys were taken from the recorded `toolDefinitions` or from the survey's reading, and some quotes in this list show a key in an output schema of the same tool rather than its input schema.
- Whether each gated tool (Poll, Yield, EndConversation, WrapUp, SendUserMessage, the goal tools, propose_skills) is enabled in a default build was not traced; a tool that turns out to be registered but disabled becomes `not-copied: not applicable` under product-parity/D46.
- The env-var names outside the filter of spec D10 were not read one by one. Names read and left to other families: `CLAUDE_CODE_DISABLE_PERMISSION_PROMPT_NOTIFY_HOOKS` (hooks, F10), `CLAUDE_BG_SESSION_PERMISSION_RULES` (F09), `CLAUDE_CHROME_PERMISSION_MODE` and the `CLAUDE_CODE_REMOTE_TOOLS_*` names (F14), `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` and `CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES` (F05), the advisor tool switches (F04), `CLAUDE_CODE_ENABLE_TASKS`, `CLAUDE_CODE_DISABLE_MCP_TASKS`, `CLAUDE_CODE_COORDINATOR_EXTRA_TOOLS`, `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS` and the worktree names (F12), the `MCP_*` and `CLAUDE_CODE_MCP_*` names (F11), the host diff names `CLAUDE_CODE_HOST_HONORS_DEFAULT_TO_NO_IN_DIFF` and `CLAUDE_CODE_HOST_READS_NO_BASH_EDIT_DIFF` (F13), the `SELF_HOSTED_RUNNER_*` names (F14), and `SHELL`, which is read for more than the Bash tool.
- The option `--json` of `edit-sandbox-settings` is a `.requiredOption(`, which the option search does not return; it belongs to R49.
- The result texts of every tool, the rule-lint warnings (F09) and the hosted tools' dialogs were not listed one by one.
