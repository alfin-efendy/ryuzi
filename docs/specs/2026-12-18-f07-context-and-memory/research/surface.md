# Surface: F07 Context and memory

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F07, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--append-subagent-system-prompt` | option | chunk-ht86dyvc.js: "new wi("--append-subagent-system-prompt <prompt>"" | R18 |
| `--append-subagent-system-prompt-file` | option | chunk-ht86dyvc.js: "new wi("--append-subagent-system-prompt-file <file>"" | R18 |
| `--append-system-prompt` | option | chunk-ht86dyvc.js: "new wi("--append-system-prompt <prompt>"" | R14 |
| `--append-system-prompt-file` | option | chunk-ht86dyvc.js: "new wi("--append-system-prompt-file <file>"" | R14 |
| `--autocompact` | option | chunk-ht86dyvc.js: "new wi("--autocompact <auto" | R38 |
| `--exclude-dynamic-system-prompt-sections` | option | chunk-ht86dyvc.js: "new wi("--exclude-dynamic-system-prompt-sections"" | R16 |
| `--instruction-dirs` | option | chunk-ht86dyvc.js: "new wi("--instruction-dirs <json>"" | R7 |
| `--system-prompt` | option | chunk-ht86dyvc.js: "new wi("--system-prompt <prompt>"" | R13 |
| `--system-prompt-file` | option | chunk-ht86dyvc.js: "new wi("--system-prompt-file <file>"" | R13 |
| `--system-prompt-snapshot` | option | chunk-ht86dyvc.js: "new wi("--system-prompt-snapshot <on" | R17 |
| `/autocompact` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"autocompact",description:"Set how full the context gets" | R38 |
| `/cd` | slash-command | chunk-apeq4vjx.js: "name:"cd",description:"Move this session to a new working directory",argumentHint:"<path>"},wKn=Gus" | R50 |
| `/compact` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"compact",description:"Free up context by summarizing" | R35 |
| `/context` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"context",supportsNonInteractive:!0,description:"Show current context usage"" | R34 |
| `/init` | slash-command | chunk-apeq4vjx.js: "type:"prompt",name:"init"" | R46 |
| `/memory` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"memory",description:"Edit CLAUDE.md files and memory settings"" | R32 |
| `/pause-memory` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"pause-memory",aliases:["memory-pause","toggle-memory"]" | R43 |
| `attribution` | setting-key | chunk-w5hzhzjk.js: ",attribution:()=>{let l=u({commit:n().optional().describe("Attribution text for git commits, including any" | R49 |
| `autoCompactEnabled` | setting-key | chunk-w5hzhzjk.js: "autoCompactEnabled:()=>M(" | R37 |
| `autoCompactOfferAnswer` | setting-key | chunk-w5hzhzjk.js: "autoCompactOfferAnswer:()=>u(" | R41 |
| `autoCompactRaisedForLoad` | setting-key | chunk-w5hzhzjk.js: "autoCompactRaisedForLoad:()=>M(" | R41 |
| `autoCompactWindow` | setting-key | chunk-w5hzhzjk.js: "autoCompactWindow:()=>Mi(" | R37 |
| `autoDreamEnabled` | setting-key | chunk-w5hzhzjk.js: "autoDreamEnabled:()=>M(" | R44 |
| `autoMemoryDirectory` | setting-key | chunk-w5hzhzjk.js: "autoMemoryDirectory:()=>n(" | R42 |
| `autoMemoryEnabled` | setting-key | chunk-w5hzhzjk.js: "autoMemoryEnabled:()=>M(" | R42 |
| `claudeMd` | setting-key | chunk-w5hzhzjk.js: "claudeMd:()=>n(" | R9 |
| `claudeMdExcludes` | setting-key | chunk-w5hzhzjk.js: "claudeMdExcludes:()=>P(" | R8 |
| `doneMeansMerged` | setting-key | chunk-w5hzhzjk.js: ",doneMeansMerged:()=>M().optional().describe("@internal When true, Claude keeps working until the PR is ready " | R47 |
| `idleCompaction` | setting-key | chunk-w5hzhzjk.js: "idleCompaction:()=>M(" | R39 |
| `includeCoAuthoredBy` | setting-key | chunk-w5hzhzjk.js: ",includeCoAuthoredBy:()=>M().optional().describe("Deprecated: Use attribution instead. Whether to include Clau" | R49 |
| `includeGitInstructions` | setting-key | chunk-w5hzhzjk.js: "includeGitInstructions:()=>M(" | R19 |
| `language` | setting-key | chunk-w5hzhzjk.js: ",language:()=>n().optional().describe('Preferred language for Claude responses and voice dictation (e.g." | R51 |
| `modelSettings.<model>.autoCompactWindow` | setting-key | chunk-w5hzhzjk.js: "Auto-compact window for this model, in tokens (at least 100000)" | R38 |
| `precomputeArmTokens` | setting-key | chunk-w5hzhzjk.js: "precomputeArmTokens:()=>T(" | R41 |
| `precomputeCompactionEnabled` | setting-key | chunk-w5hzhzjk.js: "precomputeCompactionEnabled:()=>M(" | R39 |
| `promptCacheTtl` | setting-key | chunk-w5hzhzjk.js: "promptCacheTtl:()=>B(" | R30 |
| `subagentPromptCacheTtl` | setting-key | chunk-w5hzhzjk.js: "subagentPromptCacheTtl:()=>B(" | R30 |
| `totalTokensReminder` | setting-key | chunk-w5hzhzjk.js: ",totalTokensReminder:()=>B(["off","infinite","fixed","countdown","padded-countdown"]).optional().describe("@in" | R47 |
| `totalTokensReminderAfterUserTurn` | setting-key | chunk-w5hzhzjk.js: ",totalTokensReminderAfterUserTurn:()=>M().optional().describe("@internal When true, emit the totalTokensRemind" | R47 |
| `totalTokensReminderBudget` | setting-key | chunk-w5hzhzjk.js: ",totalTokensReminderBudget:()=>T().int().positive().optional().describe("@internal Starting budget (tokens) fo" | R47 |
| `CLAUDE_AFTER_LAST_COMPACT` | env-var | chunk-gw03y702.js: "CLAUDE_AFTER_LAST_COMPACT:()=>lc" | R47 |
| `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` | env-var | chunk-gw03y702.js: "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE:()=>uc" | R37 |
| `CLAUDE_BG_AUTO_MEMORY_OFF` | env-var | chunk-gw03y702.js: "CLAUDE_BG_AUTO_MEMORY_OFF:()=>Yc" | R47 |
| `CLAUDE_BG_MEMORY_TOGGLED_OFF` | env-var | chunk-gw03y702.js: "CLAUDE_BG_MEMORY_TOGGLED_OFF:()=>Wc" | R47 |
| `CLAUDE_CODE_ACCOUNT_AUTO_COMPACT_WINDOWS` | env-var | strings 2.1.358: "CLAUDE_CODE_ACCOUNT_AUTO_COMPACT_WINDOWS" | R41 |
| `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD:()=>LR" | R7 |
| `CLAUDE_CODE_APPEND_PROMPT_HEAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_APPEND_PROMPT_HEAD:()=>RR" | R47 |
| `CLAUDE_CODE_ATTACHMENTS_IN_USER_DATA` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ATTACHMENTS_IN_USER_DATA:()=>FC" | R47 |
| `CLAUDE_CODE_ATTRIBUTION_ANNOUNCEMENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ATTRIBUTION_ANNOUNCEMENT:()=>Mn" | R47 |
| `CLAUDE_CODE_ATTRIBUTION_STATUS_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ATTRIBUTION_STATUS_TIMEOUT_MS:()=>BR" | R47 |
| `CLAUDE_CODE_AUTO_COMPACT_WINDOW` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTO_COMPACT_WINDOW:()=>bR" | R37 |
| `CLAUDE_CODE_BLOCKING_LIMIT_OVERRIDE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BLOCKING_LIMIT_OVERRIDE:()=>mR"; chunk-apeq4vjx.js: "testBlockingOverride:_?k_(_):void 0" | R37 |
| `CLAUDE_CODE_CHILD_NOTES_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CHILD_NOTES_DIR:()=>vU" | R47 |
| `CLAUDE_CODE_COLD_COMPACT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COLD_COMPACT:()=>wC" | R47 |
| `CLAUDE_CODE_DISABLE_ATTACHMENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ATTACHMENTS:()=>wr" | R26 |
| `CLAUDE_CODE_DISABLE_ATTRIBUTION_BASELINE_REUSE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ATTRIBUTION_BASELINE_REUSE:()=>uR" | R47 |
| `CLAUDE_CODE_DISABLE_ATTRIBUTION_CROSS_REPO` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ATTRIBUTION_CROSS_REPO:()=>hr" | R47 |
| `CLAUDE_CODE_DISABLE_AUTO_MEMORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_AUTO_MEMORY:()=>jr" | R42 |
| `CLAUDE_CODE_DISABLE_CFC_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_CFC_PROMPT:()=>Ce" | R47 |
| `CLAUDE_CODE_DISABLE_CLAUDE_MDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_CLAUDE_MDS:()=>Ae" | R6 |
| `CLAUDE_CODE_DISABLE_FILE_MENTIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_FILE_MENTIONS:()=>Me" | R26 |
| `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS:()=>ae" | R19 |
| `CLAUDE_CODE_DISABLE_MEMORY_BULK_INFLATE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MEMORY_BULK_INFLATE:()=>be" | R45 |
| `CLAUDE_CODE_DISABLE_MEMORY_MASS_DELETE_HOLD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MEMORY_MASS_DELETE_HOLD:()=>He" | R45 |
| `CLAUDE_CODE_DISABLE_MEMORY_PERIODIC_RESYNC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MEMORY_PERIODIC_RESYNC:()=>Ge" | R45 |
| `CLAUDE_CODE_DISABLE_MEMORY_RO_UNSAVED_NOTICE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MEMORY_RO_UNSAVED_NOTICE:()=>me" | R45 |
| `CLAUDE_CODE_DISABLE_MEMORY_STREAM_LIST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MEMORY_STREAM_LIST:()=>Fe" | R45 |
| `CLAUDE_CODE_DISABLE_ORG_MEMORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ORG_MEMORY:()=>Xe" | R45 |
| `CLAUDE_CODE_DISABLE_PRECOMPACT_SKIP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_PRECOMPACT_SKIP:()=>Je" | R47 |
| `CLAUDE_CODE_ENABLE_APPEND_SUBAGENT_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_APPEND_SUBAGENT_PROMPT:()=>us" | R18 |
| `CLAUDE_CODE_ENABLE_TOKEN_USAGE_ATTACHMENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_TOKEN_USAGE_ATTACHMENT:()=>tn" | R27 |
| `CLAUDE_CODE_FETCH_PERSONAL_CLOUD_CONFIGURATION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FETCH_PERSONAL_CLOUD_CONFIGURATION:()=>ci" | R47 |
| `CLAUDE_CODE_FORCE_EVALUATE_MEMORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_EVALUATE_MEMORY:()=>ox" | R47 |
| `CLAUDE_CODE_FORCE_MEMORY_SURVEY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_MEMORY_SURVEY:()=>tx" | R47 |
| `CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS:()=>jp" | R39 |
| `CLAUDE_CODE_IDLE_THRESHOLD_MINUTES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IDLE_THRESHOLD_MINUTES:()=>dN" | R39 |
| `CLAUDE_CODE_IDLE_TOKEN_THRESHOLD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_IDLE_TOKEN_THRESHOLD:()=>fN" | R39 |
| `CLAUDE_CODE_KEEP_AGENT_MEMORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_KEEP_AGENT_MEMORY:()=>Si" | R42 |
| `CLAUDE_CODE_MAX_CONTEXT_TOKENS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_CONTEXT_TOKENS:()=>iM" | R37 |
| `CLAUDE_CODE_MEMORY_CONTEXT_NO_WAIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MEMORY_CONTEXT_NO_WAIT:()=>Li" | R45 |
| `CLAUDE_CODE_MEMORY_PUSH_DELETE_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MEMORY_PUSH_DELETE_MODE:()=>fe" | R45 |
| `CLAUDE_CODE_MEMORY_SUBAGENT_APPEND` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MEMORY_SUBAGENT_APPEND:()=>Ti" | R42 |
| `CLAUDE_CODE_MESSAGES_PROMPT_CACHE_TTL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MESSAGES_PROMPT_CACHE_TTL:()=>LA" | R30 |
| `CLAUDE_CODE_NEW_INIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NEW_INIT:()=>cD" | R53 |
| `CLAUDE_CODE_NORMALIZE_PREFIX_CACHE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NORMALIZE_PREFIX_CACHE:()=>UD" | R47 |
| `CLAUDE_CODE_NORMALIZE_PREFIX_CACHE_VERIFY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NORMALIZE_PREFIX_CACHE_VERIFY:()=>v_" | R47 |
| `CLAUDE_CODE_PERFORCE_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PERFORCE_MODE:()=>$p" | R20 |
| `CLAUDE_CODE_PERSONAL_CONFIG_FIX` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PERSONAL_CONFIG_FIX:()=>qp" | R47 |
| `CLAUDE_CODE_POST_TURN_MEMORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POST_TURN_MEMORY:()=>Dx" | R45 |
| `CLAUDE_CODE_POST_TURN_MEMORY_CONFIG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POST_TURN_MEMORY_CONFIG:()=>sU" | R45 |
| `CLAUDE_CODE_POST_TURN_MEMORY_SYNC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POST_TURN_MEMORY_SYNC:()=>Ox" | R45 |
| `CLAUDE_CODE_PROMPT_CACHE_TTL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROMPT_CACHE_TTL:()=>OA" | R30 |
| `CLAUDE_CODE_REMOTE_MEMORY_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_MEMORY_DIR:()=>MU" | R45 |
| `CLAUDE_CODE_REMOVE_PROMPT_STRINGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOVE_PROMPT_STRINGS:()=>ks" | R47 |
| `CLAUDE_CODE_RESTRICT_PERSONAL_CONFIG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESTRICT_PERSONAL_CONFIG:()=>xx" | R47 |
| `CLAUDE_CODE_SCRATCHPAD_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SCRATCHPAD_DIR:()=>KU" | R47 |
| `CLAUDE_CODE_SESSION_START_ANNOUNCEMENTS_BEFORE_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_START_ANNOUNCEMENTS_BEFORE_PROMPT:()=>Yx" | R47 |
| `CLAUDE_CODE_SIMPLE_SYSTEM_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SIMPLE_SYSTEM_PROMPT:()=>QU" | R47 |
| `CLAUDE_CODE_SLEEP_COMPACT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SLEEP_COMPACT:()=>$U" | R39 |
| `CLAUDE_CODE_SLEEP_COMPACT_AFTER_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SLEEP_COMPACT_AFTER_MS:()=>qU" | R39 |
| `CLAUDE_CODE_SUBAGENT_CACHE_EVICT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_CACHE_EVICT:()=>WD" | R47 |
| `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL:()=>AA" | R30 |
| `CLAUDE_CODE_SUBAGENT_PROMPT_SNAPSHOT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_PROMPT_SNAPSHOT:()=>YD" | R17 |
| `CLAUDE_CODE_SUPPRESS_SESSION_ATTRIBUTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUPPRESS_SESSION_ATTRIBUTION:()=>gD" | R49 |
| `CLAUDE_CODE_SYSTEM_PROMPT_FEATURE_FLAG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYSTEM_PROMPT_FEATURE_FLAG:()=>EI" | R47 |
| `CLAUDE_CODE_SYSTEM_PROMPT_GB_FEATURE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYSTEM_PROMPT_GB_FEATURE:()=>rI" | R47 |
| `CLAUDE_CODE_TOTAL_TOKENS_REMINDER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOTAL_TOKENS_REMINDER:()=>On" | R47 |
| `CLAUDE_CODE_TOTAL_TOKENS_REMINDER_AFTER_USER_TURN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOTAL_TOKENS_REMINDER_AFTER_USER_TURN:()=>xn" | R47 |
| `CLAUDE_CODE_TOTAL_TOKENS_REMINDER_BUDGET` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOTAL_TOKENS_REMINDER_BUDGET:()=>An" | R47 |
| `CLAUDE_CODE_TURN_UPDATES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TURN_UPDATES:()=>Bn" | R47 |
| `CLAUDE_CODE_UPLOADS_KEPT_IN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_UPLOADS_KEPT_IN:()=>dC" | R47 |
| `CLAUDE_COWORK_MEMORY_EXTRA_GUIDELINES` | env-var | chunk-gw03y702.js: "CLAUDE_COWORK_MEMORY_EXTRA_GUIDELINES:()=>bI" | R45 |
| `CLAUDE_COWORK_MEMORY_GUIDELINES` | env-var | chunk-gw03y702.js: "CLAUDE_COWORK_MEMORY_GUIDELINES:()=>HI" | R45 |
| `CLAUDE_COWORK_MEMORY_INDEX_CONTENT` | env-var | chunk-gw03y702.js: "CLAUDE_COWORK_MEMORY_INDEX_CONTENT:()=>GI" | R45 |
| `CLAUDE_COWORK_MEMORY_PATH_OVERRIDE` | env-var | chunk-gw03y702.js: "CLAUDE_COWORK_MEMORY_PATH_OVERRIDE:()=>mI" | R45 |
| `CLAUDE_MEMORY_STORES` | env-var | chunk-gw03y702.js: "CLAUDE_MEMORY_STORES:()=>YI" | R45 |
| `DISABLE_AUTO_COMPACT` | env-var | chunk-gw03y702.js: "DISABLE_AUTO_COMPACT:()=>mO" | R37 |
| `DISABLE_COMPACT` | env-var | chunk-0rpa05hx.js: "process.env.DISABLE_COMPACT" | R36 |
| `DISABLE_PROMPT_CACHING` | env-var | chunk-gw03y702.js: "DISABLE_PROMPT_CACHING:()=>kO" | R29 |
| `DISABLE_PROMPT_CACHING_FABLE` | env-var | chunk-gw03y702.js: "DISABLE_PROMPT_CACHING_FABLE:()=>QO" | R29 |
| `DISABLE_PROMPT_CACHING_HAIKU` | env-var | chunk-gw03y702.js: "DISABLE_PROMPT_CACHING_HAIKU:()=>jO" | R29 |
| `DISABLE_PROMPT_CACHING_MYTHOS` | env-var | chunk-gw03y702.js: "DISABLE_PROMPT_CACHING_MYTHOS:()=>zO" | R29 |
| `DISABLE_PROMPT_CACHING_OPUS` | env-var | chunk-gw03y702.js: "DISABLE_PROMPT_CACHING_OPUS:()=>ZO" | R29 |
| `DISABLE_PROMPT_CACHING_SONNET` | env-var | chunk-gw03y702.js: "DISABLE_PROMPT_CACHING_SONNET:()=>JO" | R29 |
| `ENABLE_PROMPT_CACHING_1H` | env-var | chunk-gw03y702.js: "ENABLE_PROMPT_CACHING_1H:()=>CA" | R30 |
| `ENABLE_PROMPT_CACHING_1H_BEDROCK` | env-var | chunk-gw03y702.js: "ENABLE_PROMPT_CACHING_1H_BEDROCK:()=>DA" | R30 |
| `FORCE_PROMPT_CACHING_5M` | env-var | chunk-gw03y702.js: "FORCE_PROMPT_CACHING_5M:()=>iA" | R30 |
| `SYSTEM_REMINDER_MEMORY_CONTEXT` | env-var | chunk-gw03y702.js: "SYSTEM_REMINDER_MEMORY_CONTEXT:()=>Ai" | R45 |
| `USE_API_CONTEXT_MANAGEMENT` | env-var | chunk-gw03y702.js: "USE_API_CONTEXT_MANAGEMENT:()=>NA" | R47 |
| `# Environment update` | other | chunk-apeq4vjx.js: "$gr="# Environment update"" | R22 |
| `.claude/CLAUDE.md` | other | chunk-apeq4vjx.js: "Pk(".claude","CLAUDE.md"),"CLAUDE.local.md"]" | R1 |
| `.claude/rules` | other | chunk-apeq4vjx.js: "N4(".claude","AGENTS.md"),N4(".claude","rules")]" | R2 |
| `~/.claude/rules` | other | chunk-48dbct1s.js: "function Bgn(){return et(rt(),"rules")}" | R2 |
| `200-line or 25KB load limit` | other | changelog 2.1.354: "when auto memory's `MEMORY.md` is over its 200-line or 25KB load limit" | R52 |
| `Additional working directories:` | other | chunk-apeq4vjx.js: ""Additional working directories:"" | R20 |
| `Additional working directories added:` | other | chunk-apeq4vjx.js: "if(g.added.length>0)s.push("Additional working directories added:"" | R48 |
| `AGENTS.md` | other | chunk-apeq4vjx.js: "BY=Object.freeze(["AGENTS.md",".claude/AGENTS.md"])" | R1 |
| `Allow external CLAUDE.md file imports?` | other | chunk-hazx8h7g.js: "E="Allow external CLAUDE.md file imports?"" | R4 |
| `CLAUDE.local.md` | other | chunk-apeq4vjx.js: ""CLAUDE.md",Pk(".claude","CLAUDE.md"),"CLAUDE.local.md"]" | R1 |
| `CLAUDE.md` | other | chunk-apeq4vjx.js: "var nVr=["CLAUDE.md",Pk(".claude","CLAUDE.md"),"CLAUDE.local.md"]" | R1 |
| `Closed memory` | other | chunk-tbb2gk8r.js: "onCancel:()=>{b("Closed memory"" | R32 |
| `Codebase and user instructions are shown below.` | other | chunk-5j9ffekg.js: "WNi="Codebase and user instructions are shown below." | R23 |
| `Compacted while idle, before the prompt cache expired` | other | chunk-apeq4vjx.js: "bld='Compacted while idle, before the prompt cache expired" | R39 |
| `Compaction canceled.` | other | chunk-64zqw1hy.js: "throw new xe("Compaction canceled.")" | R36 |
| `Compaction failed` | other | chunk-ctb1vsm8.js: "attached media exceeds size limits" | R36 |
| `Conversation compacted` | other | chunk-7efwbsvy.js: "text:'Conversation compacted${So}'" | R35 |
| `Couldn't move to` | other | chunk-wzsfm6gq.js: "The directory may no longer exist, or the session couldn't be moved." | R50 |
| `Error during compaction:` | other | chunk-ctb1vsm8.js: "d1o="Error during compaction: "" | R36 |
| `Error reading system prompt file:` | other | chunk-8wnzpmd9.js: "Error reading system prompt file: ${d(s)}" | R15 |
| `Error: Append subagent system prompt file not found:` | other | chunk-8wnzpmd9.js: "Error: Append subagent system prompt file not found: ${e}" | R18 |
| `Error: Append system prompt file not found:` | other | chunk-8wnzpmd9.js: "Error: Append system prompt file not found: ${Oo(e.appendSyste" | R15 |
| `Error: System prompt file not found:` | other | chunk-8wnzpmd9.js: "Error: System prompt file not found: ${Oo(e.systemPromptFile)}" | R15 |
| `hasClaudeMdExternalIncludesApproved` | other | chunk-48dbct1s.js: "hasClaudeMdExternalIncludesApproved:!1,hasClaudeMdExternalIncludesWarningShown:!1" | R4 |
| `instruction files add up to` | other | chunk-95501bc6.js: "instruction files"]})," add up to "" | R10 |
| `Instruction files will impact performance:` | other | chunk-qpykgg62.js: "Instruction files will impact performance: ${c.summary.fileCount} files" | R10 |
| `Is a git repository:` | other | chunk-apeq4vjx.js: "Is a git repository: ${e.isGitRepo}" | R20 |
| `MEMORY.md` | other | chunk-11k9jjvb.js: "var w="MEMORY.md",_="Index of saved memories"" | R42 |
| `No messages to compact` | other | chunk-ctb1vsm8.js: "var l1o="No messages to compact"" | R36 |
| `Not enough messages to compact.` | other | chunk-apeq4vjx.js: "JQe="Not enough messages to compact."" | R36 |
| `Open auto-memory folder` | other | chunk-ee91mc9h.js: "label:"Open auto-memory folder"" | R32 |
| `Recalled <n> memories` | other | chunk-d6s07s7y.js: "children:["Recalled ",W," "" | R42 |

## Completeness

Searched, with the commands of the root spec, run on 2026-12-18 from the reference's `modules` folder:

- `option`: 124 lines of the first command and 121 of the second, the same counts as the root spec. F07 takes the 10 root options of spec.md, "Ownership in this family". All 10 are registered in `chunk-ht86dyvc.js`.
- `subcommand`: 77 lines. None is F07's.
- `slash-command`: 101 names. F07 takes `/autocompact`, `/compact`, `/context`, `/init`, `/memory` and `/pause-memory`. The descriptors whose `name` follows other fields, read in the 23 files that `rg -l 'type:"(local|local-jsx|prompt)"' .` lists, add `statusline` (F02's) and no F07 name.
- `keybinding-action`: 178 strings. None is F07's: `command:compact` and the four `attachments:*` actions are keybindings, which are F02's.
- `setting-key`: 237 members. F07 takes the 15 top-level keys of the rows above, chosen by reading the description of each key whose name or description names compaction, memory, instruction files, the system prompt or the prompt cache. The nested members were not read one by one.
- `env-var`: 1427 registry names and 390 `process.env` names, 1547 distinct. The filter of spec D7 selected 99 names; reading each kept 61 of them. Two more, `CLAUDE_CODE_SUBAGENT_PROMPT_SNAPSHOT` and `CLAUDE_CODE_ENABLE_APPEND_SUBAGENT_PROMPT`, were found by reading the code of `--system-prompt-snapshot` and `--append-subagent-system-prompt`: 63 rows in all. `DISABLE_COMPACT` is a `process.env` name only.
- `hook-event`: 35 names. None is F07's: `PreCompact`, `PostCompact` and `InstructionsLoaded` are F10's (spec D3).
- `tool`: 52 files and 93 definitions. None is F07's: the memory store tools ("list the memory stores", "read a document", "save a document") and `Read`, `Grep`, `Glob` and `ToolSearch` are F08's (spec D1). `tool-input-key` was not read for F07, because F07 owns no tool.
- `message-subtype`: 83 type and subtype pairs and 5 result variants. All are F01's; the six that this family's behaviour writes are cited in spec.md, "Notes on the rows".
- `control-subtype`: 111 and 177. None is F07's: `get_context_usage` and `get_memory_dialog` are F11's.
- `other`: the instruction file names and the rules folder (`chunk-apeq4vjx.js`), the auto-memory index (`chunk-11k9jjvb.js`), the external-imports dialog and its project flags (`chunk-hazx8h7g.js`, `chunk-48dbct1s.js`), the system prompt file errors (`chunk-8wnzpmd9.js`), the environment message, its update and the update after a granted folder (`chunk-apeq4vjx.js`), the instructions reminder (`chunk-5j9ffekg.js`), the Memory panel's strings (`chunk-tbb2gk8r.js`, `chunk-ee91mc9h.js`) and the compaction messages (`chunk-apeq4vjx.js`, `chunk-7efwbsvy.js`, `chunk-ctb1vsm8.js`), read in the chunks named in their rows.

Not reached:

- The env-var names outside the filter of spec D7 were not read one by one, so a name whose effect may be F07's but whose name does not show it is left to the family that reads it. Read while tracing the rows, and left to other families: `CLAUDE_CODE_TOTAL_TOKENS_REMINDER` and its two variants (F05, the task budget), `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS` and the two PDF page limits (F08, `Read`), `CLAUDE_CODE_PLUGIN_RULES` (F10).
- The 38 names that the filter selected and reading gave to other families: `CLAUDE_CODE_DISABLE_1M_CONTEXT` and `CLAUDE_CODE_SKIP_MODEL_ACCESS_MEMORY` (F04, Models); `CLAUDE_CODE_RESUME_TOLERATES_CONTEXT_APPENDS`, `CLAUDE_CODE_RESUME_TOLERATES_CONTEXT_SEEDS` and `CLAUDE_CODE_ENABLE_AWAY_SUMMARY` (F06); `CLAUDE_CODE_AUTO_MODE_FULL_CONTEXT`, `CLAUDE_CODE_CLASSIFIER_SUMMARY` and `CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS` (F08); `CLAUDE_CODE_PLUGIN_CACHE_DIR`, `CLAUDE_CODE_PLUGIN_USE_ZIP_CACHE` and `CLAUDE_CODE_MCP_MEMORY_CGROUP` (F10, F11); `CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES`, `CLAUDE_CODE_DISABLE_AGENT_PROGRESS_SUMMARIES` and `CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES` (F12 and F01); `MCP_DISCOVERY_CACHE`, `MCP_DISCOVERY_CACHE_MAX_STALE_S`, `MCP_DISCOVERY_CACHE_STRIKES` and `MCP_DISCOVERY_CACHE_TTL_S` (F11); `CLAUDE_CODE_ATTACHMENTS_BY_PATH` (F13); `CLAUDE_CODE_ATTACHMENTS_IN_USER_DATA`, `CLAUDE_AFTER_LAST_COMPACT` and the seven `CLAUDE_BRIDGE_REATTACH_*` names (F14); `AWS_LOGIN_CACHE_DIRECTORY`, `CLAUDE_CODE_SKIP_AWS_CRED_CACHE`, `CLAUDE_CODE_FEDERATION_CACHE_DIR`, `CLAUDE_CODE_FEATURE_FLAGS_KICK_ON_WARM_CACHE`, `CLAUDE_CODE_GROWTHBOOK_KICK_ON_WARM_CACHE`, `CLAUDE_CODE_GB_DISK_CACHE_WHEN_TELEMETRY_OFF` and `XDG_CACHE_HOME` (caches of credentials, feature flags and the profile, F04 and F15); `CLAUDE_CODE_TOOL_MEMORY_LIMIT`, `CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE` and `CLAUDE_CODE_WARN_MEMORY_FREE_GIB` (the memory of processes, F08 and F15). These placements are a reading, not a check of the other families' surface lists.
- `CLAUDE_CODE_SIMPLE`, which `--bare` sets, goes with `--bare` to F01 (spec D2).
- `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS` and `CLAUDE_CODE_SIMULATE_PROXY_USAGE` move the cache marker (`tests/fixtures/context/message-cache-marker-print.json`), but their main effect is the request's betas and usage; they are left to F04 and F05.
- The text of the reference's own prompts (the main system prompt, the compaction instructions, the `/init` prompt, the reminders) was not listed: Ryuzi writes its own (ADR 0025).
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 32 rows here (1 `slash-command`, 7 `setting-key`, 24 `env-var`) under R20, R39, R47, R49, R50, R51. The reading of the changes up to 2.1.358 and the second reading of 2.1.337 on 2027-01-01 added 13 rows (1 `setting-key`, 3 `env-var`, 9 `other`) under R2, R10, R36, R37, R38, R41, R42, R50, R52 and R53. `CLAUDE_CODE_NEW_INIT` was f02/R72's. `CLAUDE_CODE_BLOCKING_LIMIT_OVERRIDE` stood in no list: F04 had read it as one of its own. Of `CLAUDE_CODE_ACCOUNT_AUTO_COMPACT_WINDOWS` only the name is known, from the strings of 2.1.358. It is placed beside the compaction settings that a host hands over, because the windows saved to an account of the vendor are not Ryuzi's. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
