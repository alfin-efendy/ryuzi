# Surface: F12 background and delegated work

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F12, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--agent` | option | chunk-ht86dyvc.js: ".option("--agent <agent>","Agent for the current session" | R15 |
| `--agent-color` | option | chunk-ht86dyvc.js: "new wi("--agent-color <color>","Teammate UI color")" | R63 |
| `--agent-id` | option | chunk-ht86dyvc.js: "new wi("--agent-id <id>","Teammate agent ID")" | R63 |
| `--agent-name` | option | chunk-ht86dyvc.js: "new wi("--agent-name <name>","Teammate display name")" | R63 |
| `--agent-type` | option | chunk-ht86dyvc.js: "new wi("--agent-type <type>","Custom agent type for this teammate")" | R63 |
| `--agents` | option | chunk-ht86dyvc.js: ".option("--agents <json-or-file>"" | R14 |
| `--agents-view-if-allowed` | option | chunk-ht86dyvc.js: "new wi("--agents-view-if-allowed")" | R42 |
| `--bg / --background` | option | chunk-ht86dyvc.js: "new wi("--bg, --background","Start the session in the background" | R39 |
| `--lead-verify-key` | option | chunk-ht86dyvc.js: "new wi("--lead-verify-key <time.key>"" | R88 |
| `--messaging-socket-path` | option | chunk-ht86dyvc.js: "new wi("--messaging-socket-path <path>","Cross-session messaging server path: a Unix domain socket on Mac/Linu" | R20 |
| `--parent-session-id` | option | chunk-ht86dyvc.js: "new wi("--parent-session-id <id>","Parent session ID for analytics correlation")" | R76 |
| `--proactivity` | option | chunk-ht86dyvc.js: "new wi("--proactivity <level>",void 0)" | R75 |
| `--team-name` | option | chunk-ht86dyvc.js: "new wi("--team-name <name>","Team name for teammate coordination")" | R63 |
| `--teammate-mode` | option | chunk-ht86dyvc.js: "new wi("--teammate-mode <mode>"" | R62 |
| `--tmux` | option | chunk-ht86dyvc.js: "o.option("--tmux","Create a tmux session for the worktree" | R57 |
| `--worktree / -w` | option | chunk-ht86dyvc.js: "o.option("-w, --worktree [name]","Create a git worktree for this session" | R56 |
| `agents --add-dir` | option | chunk-sk23fbq3.js: ".option("--add-dir <directory>","Another directory Claude can access in dispatched sessions" | R42 |
| `agents --agent` | option | chunk-sk23fbq3.js: ".option("--agent <agent>","Default agent for sessions dispatched from agent view." | R42 |
| `agents --all` | option | chunk-sk23fbq3.js: ".option("--all","With --json: also include completed background sessions")" | R41 |
| `agents --allow-dangerously-skip-permissions` | option | chunk-sk23fbq3.js: ".option("--allow-dangerously-skip-permissions","Make bypass-permissions mode available to dispatched" | R42 |
| `agents --cwd` | option | chunk-sk23fbq3.js: ".option("--cwd <path>","Show only background sessions started under <path>")" | R41 |
| `agents --dangerously-skip-permissions` | option | chunk-sk23fbq3.js: ".option("--dangerously-skip-permissions","Alias for --permission-mode bypassPermissions").option("--allow-dangerously-skip-permissions","Make" | R42 |
| `agents --effort` | option | chunk-sk23fbq3.js: ".option("--effort <level>","Default effort level for sessions dispatched from agent view")" | R42 |
| `agents --inherit-permission-mode` | option | chunk-sk23fbq3.js: "new wi("--inherit-permission-mode <mode>").hideHelp()).option("--dangerously-skip-permissions"" | R42 |
| `agents --json` | option | chunk-sk23fbq3.js: ".option("--json","Print active sessions (interactive and background) as a JSON array" | R41 |
| `agents --managed-settings` | option | chunk-sk23fbq3.js: "new wi("--managed-settings <json>").hideHelp()).option("--mcp-config <config>","MCP server configuration to apply to dispatched" | R42 |
| `agents --mcp-config` | option | chunk-sk23fbq3.js: ".option("--mcp-config <config>","MCP server configuration to apply to dispatched sessions" | R42 |
| `agents --model` | option | chunk-sk23fbq3.js: "model for sessions dispatched from agent view").option("--effort" | R42 |
| `agents --permission-mode` | option | chunk-sk23fbq3.js: ".option("--permission-mode <mode>","Default permission mode for sessions dispatched from agent view")" | R42 |
| `agents --plugin-dir` | option | chunk-sk23fbq3.js: ".option("--plugin-dir <path>","Load plugins from this directory for the agent view and dispatched" | R42 |
| `agents --plugin-dir-no-mcp` | option | chunk-sk23fbq3.js: "new wi("--plugin-dir-no-mcp <path>","Like --plugin-dir but doesn't read this plugin's .mcp.json").hideHelp()).option("--settings <file-or-json>","Settings file or JSON string" | R42 |
| `agents --restricted` | option | chunk-sk23fbq3.js: ".option("--restricted","Start dispatched sessions in restricted mode")" | R42 |
| `agents --setting-sources` | option | chunk-sk23fbq3.js: ".description("Manage background agents").allowExcessArguments(!1).option("--setting-sources <sources>"" | R42 |
| `agents --settings` | option | chunk-sk23fbq3.js: ".option("--settings <file-or-json>","Settings file or JSON string to apply to the agent view" | R42 |
| `agents --strict-mcp-config` | option | chunk-sk23fbq3.js: ".option("--strict-mcp-config","Only use MCP servers from --mcp-config in dispatched sessions")" | R42 |
| `respawn --all` | option | chunk-sk23fbq3.js: "new ekt("respawn").argument("[id]").option("--all","Restart every running background session")" | R48 |
| `agents` | subcommand | chunk-sk23fbq3.js: ".command("agents").description("Manage background agents")" | R41 |
| `attach` | subcommand | chunk-sk23fbq3.js: "new ekt("attach").argument("<id" | R44 |
| `logs` | subcommand | chunk-sk23fbq3.js: "new ekt("logs").argument("<id" | R43 |
| `respawn` | subcommand | chunk-sk23fbq3.js: "new ekt("respawn").argument("[id]")" | R48 |
| `rm` | subcommand | chunk-sk23fbq3.js: "new ekt("rm").argument("<id>").description("If it's safe, remove a background session from the list" | R46 |
| `stop` | subcommand | chunk-sk23fbq3.js: "new ekt("stop").alias("kill").argument("<id>").description("Stop a background session." | R45 |
| `/agents` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"agents",description:"(removed) Ask Claude to create/manage subagents" | R26 |
| `/background` | slash-command | chunk-2r1tn8qs.js: "type:"local-jsx",name:"background",aliases:["bg"],description:"Send this session to the background" | R49 |
| `/batch` | slash-command | chunk-q28p4etq.js: "name:"batch",menuDescription:"Plan a large change; background agents each open a PR",description:"Rese" | R78 |
| `/daemon` | slash-command | chunk-dq0qkezy.js: "type:"local-jsx",name:"daemon",description:"Manage background services and routines"" | R51 |
| `/deep-research` | slash-command | chunk-g2z69syr.js: "kind:"workflow"" and chunk-5zsab5k8.js: "e="deep-research"" | R79 |
| `/list-agents` | slash-command | chunk-p24nzdnr.js: "type:"local",name:"list-agents",aliases:["peers"],description:"List subagents, teammates, and other Claude sessions" | R18 |
| `/loop` | slash-command | chunk-0mvcjxqh.js: ""loop";let D=L(h,m);if(D!==null)return D;continue}}m=M}return a.on" | R74 |
| `/stop` | slash-command | chunk-t1ea5qt1.js: "type:"local-jsx",name:"stop",description:"Stop this background session; transcript and worktree are kept"" | R50 |
| `/subtask` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"subtask",description:"Send a subagent off with your full context" | R25 |
| `/tasks` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"tasks",aliases:["bashes"],description:"View and manage this session's background work"" | R32 |
| `/workflow-launch-exec` | slash-command | chunk-apeq4vjx.js: "name:"workflow-launch-exec"" and chunk-6nwfvavx.js: "withholdScriptFromSdkEvents:u" | R72 |
| `/workflows` | slash-command | chunk-z1v0c16v.js: "type:"local-jsx",name:"workflows",aliases:[],description:"Browse running and completed workflows"" | R71 |
| `agent` | setting-key | chunk-w5hzhzjk.js: "agent:()=>n().optional().describe("Name of an agent (built-in or custom) to use for t" | R15 |
| `crossSessionInbound` | setting-key | chunk-w5hzhzjk.js: "crossSessionInbound:()=>B(aYn).optional().catch(void 0" | R20 |
| `daemonColdStart` | setting-key | chunk-w5hzhzjk.js: "daemonColdStart:()=>B(["transient" | R40 |
| `defaultToAgentsView` | setting-key | chunk-48dbct1s.js: ""leftArrowOpensAgents","defaultToAgentsView","prStatusFooterEnabled"" | R83 |
| `disableAgentView` | setting-key | chunk-w5hzhzjk.js: "disableAgentView:()=>M().optional().describe("Disable agent view (" | R52 |
| `disableWorkflows` | setting-key | chunk-w5hzhzjk.js: "disableWorkflows:()=>M().optional().describe("Disable the Workflows feature. Code Review on pull" | R67 |
| `enableWorkflows` | setting-key | chunk-w5hzhzjk.js: "enableWorkflows:()=>M().optional().describe("Enable or disable the Workflows feature for this u" | R67 |
| `isolatePeerMachines` | setting-key | chunk-w5hzhzjk.js: "isolatePeerMachines:()=>M().optional().describe("Require explicit approval before SendMessage can r" | R21 |
| `leftArrowOpensAgents` | setting-key | chunk-48dbct1s.js: ""copyOnSelect","leftArrowOpensAgents","defaultToAgentsView"" | R83 |
| `processWrapper` | setting-key | chunk-w5hzhzjk.js: ",processWrapper:()=>n().optional().describe("Corporate launcher argv prefix for the background-agent superviso" | R86 |
| `skipWorkflowUsageWarning` | setting-key | chunk-w5hzhzjk.js: "skipWorkflowUsageWarning:()=>M().optional().describe("@internal Whether the user has accepted the multi-" | R69 |
| `taskOutputMaxChars` | setting-key | chunk-w5hzhzjk.js: "taskOutputMaxChars:()=>T().int().positive().optional(" | R76 |
| `teammateMode` | setting-key | chunk-w5hzhzjk.js: "teammateMode:()=>B(mbr).optional().catch(void 0" | R62 |
| `ultracode` | setting-key | chunk-w5hzhzjk.js: "ultracode:()=>M().optional().catch(void 0).d" | R70 |
| `workflowKeywordTriggerEnabled` | setting-key | chunk-w5hzhzjk.js: "workflowKeywordTriggerEnabled:()=>M().optional().describe('Enabl" | R70 |
| `workflowSizeGuideline` | setting-key | chunk-w5hzhzjk.js: "workflowSizeGuideline:()=>B(["unrestricted" | R68 |
| `worktree` | setting-key | chunk-w5hzhzjk.js: "worktree:()=>u({symlinkDirectories:P(n()).o" | R59 |
| `worktree.baseRef` | setting-key | chunk-w5hzhzjk.js: "baseRef:B(" | R59 |
| `worktree.bgIsolation` | setting-key | chunk-w5hzhzjk.js: "bgIsolation:B(" | R54 |
| `worktree.location` | setting-key | chunk-w5hzhzjk.js: "location:n().optional().catch(void 0).describe("Directory under which Claude Code Desktop creates the worktrees" | R60 |
| `worktree.sparsePaths` | setting-key | chunk-w5hzhzjk.js: "sparsePaths:P(n()).optional().describe("Directories to include when creating worktrees" | R59 |
| `worktree.symlinkDirectories` | setting-key | chunk-w5hzhzjk.js: "worktree:()=>u({symlinkDirectories:P(n()).optional()" | R59 |
| `CLAUDE_AGENTS_SELECT` | env-var | chunk-gw03y702.js: "CLAUDE_AGENTS_SELECT:()=>Pc" | R76 |
| `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` | env-var | chunk-apeq4vjx.js: "if(r.CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS&&pe())return"none"" | R10 |
| `CLAUDE_AGENTS_SELECT_STILL_RUNNING` | env-var | strings 2.1.358: "CLAUDE_AGENTS_SELECT_STILL_RUNNING" | R76 |
| `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS:()=>BN" | R23 |
| `CLAUDE_AUTO_BACKGROUND_TASKS` | env-var | chunk-gw03y702.js: "CLAUDE_AUTO_BACKGROUND_TASKS:()=>ui" | R34 |
| `CLAUDE_BG_AUTH_SNAPSHOT_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_BG_AUTH_SNAPSHOT_PATH:()=>bc" | R76 |
| `CLAUDE_BG_BACKEND` | env-var | chunk-gw03y702.js: "CLAUDE_BG_BACKEND:()=>Hc" | R76 |
| `CLAUDE_BG_CARRIED_PROMPTS_SHA256` | env-var | chunk-gw03y702.js: "CLAUDE_BG_CARRIED_PROMPTS_SHA256:()=>$c" | R76 |
| `CLAUDE_BG_CLAIM_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_BG_CLAIM_AUTH:()=>Gc" | R76 |
| `CLAUDE_BG_DISPATCH_ENTRYPOINT` | env-var | chunk-gw03y702.js: "CLAUDE_BG_DISPATCH_ENTRYPOINT:()=>dc" | R76 |
| `CLAUDE_BG_DISPATCHER_RATE_LIMIT_TIER` | env-var | chunk-gw03y702.js: "CLAUDE_BG_DISPATCHER_RATE_LIMIT_TIER:()=>mc" | R76 |
| `CLAUDE_BG_DISPATCHER_SUBSCRIPTION_TYPE` | env-var | chunk-gw03y702.js: "CLAUDE_BG_DISPATCHER_SUBSCRIPTION_TYPE:()=>Fc" | R76 |
| `CLAUDE_BG_GATEWAY_WITHHELD` | env-var | chunk-gw03y702.js: "CLAUDE_BG_GATEWAY_WITHHELD:()=>Kc" | R76 |
| `CLAUDE_BG_ISOLATION` | env-var | chunk-gw03y702.js: "CLAUDE_BG_ISOLATION:()=>fc" | R76 |
| `CLAUDE_BG_LAUNCH_MODEL_REQUEST` | env-var | chunk-gw03y702.js: "CLAUDE_BG_LAUNCH_MODEL_REQUEST:()=>qc" | R76 |
| `CLAUDE_BG_POST_CLEAR_RESPAWN` | env-var | chunk-gw03y702.js: "CLAUDE_BG_POST_CLEAR_RESPAWN:()=>gc" | R76 |
| `CLAUDE_BG_PTY_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_BG_PTY_AUTH:()=>yc" | R76 |
| `CLAUDE_BG_RELOAD_NETWORK_RULES` | env-var | chunk-gw03y702.js: "CLAUDE_BG_RELOAD_NETWORK_RULES:()=>Jc" | R76 |
| `CLAUDE_BG_RENDEZVOUS_SOCK` | env-var | chunk-gw03y702.js: "CLAUDE_BG_RENDEZVOUS_SOCK:()=>vc" | R76 |
| `CLAUDE_BG_RV_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_BG_RV_AUTH:()=>Vc" | R76 |
| `CLAUDE_BG_SESSION_CREDENTIAL` | env-var | chunk-gw03y702.js: "CLAUDE_BG_SESSION_CREDENTIAL:()=>wc" | R76 |
| `CLAUDE_BG_SESSION_PERMISSION_RULES` | env-var | chunk-gw03y702.js: "CLAUDE_BG_SESSION_PERMISSION_RULES:()=>hc" | R76 |
| `CLAUDE_BG_SILENT_PEER_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_BG_SILENT_PEER_TIMEOUT_MS:()=>Xc" | R76 |
| `CLAUDE_BG_SOCK_ADMIT_SILENT_PEERS` | env-var | chunk-gw03y702.js: "CLAUDE_BG_SOCK_ADMIT_SILENT_PEERS:()=>kc" | R76 |
| `CLAUDE_BG_SOCKET_TOKENS_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_BG_SOCKET_TOKENS_PATH:()=>jc" | R76 |
| `CLAUDE_BG_SOURCE` | env-var | chunk-gw03y702.js: "CLAUDE_BG_SOURCE:()=>Zc" | R76 |
| `CLAUDE_BG_STARTUP_WEDGE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_BG_STARTUP_WEDGE_MS:()=>uN" | R76 |
| `CLAUDE_BG_TCC_DISCLAIMED` | env-var | chunk-gw03y702.js: "CLAUDE_BG_TCC_DISCLAIMED:()=>Qc" | R76 |
| `CLAUDE_BG_WORKSPACE_TRUSTED` | env-var | chunk-gw03y702.js: "CLAUDE_BG_WORKSPACE_TRUSTED:()=>zc" | R76 |
| `CLAUDE_CLIENT_PRESENCE_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CLIENT_PRESENCE_FILE:()=>OR" | R76 |
| `CLAUDE_CODE_AGENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AGENT:()=>TR" | R76 |
| `CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES:()=>cR" | R22 |
| `CLAUDE_CODE_BASE_REF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASE_REF:()=>HR" | R65 |
| `CLAUDE_CODE_BASE_REFS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASE_REFS:()=>GR" | R65 |
| `CLAUDE_CODE_BG_CLASSIFIER_MODEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BG_CLASSIFIER_MODEL:()=>HP" | R55 |
| `CLAUDE_CODE_BG_TASKS_REPORT_RUNNING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BG_TASKS_REPORT_RUNNING:()=>nr" | R34 |
| `CLAUDE_CODE_COORDINATOR_EXTRA_TOOLS` | env-var | chunk-cny1t91e.js: "process.env.CLAUDE_CODE_COORDINATOR_EXTRA_TOOLS" | R65 |
| `CLAUDE_CODE_COORDINATOR_FORCE_WORKER_INHERIT_MODEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COORDINATOR_FORCE_WORKER_INHERIT_MODEL:()=>Cr" | R65 |
| `CLAUDE_CODE_COORDINATOR_MODE` | env-var | chunk-pm44h3fg.js: "process.env.CLAUDE_CODE_COORDINATOR_MODE" | R65 |
| `CLAUDE_CODE_COORDINATOR_SKILL_GUIDANCE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COORDINATOR_SKILL_GUIDANCE:()=>Wi" | R65 |
| `CLAUDE_CODE_DAEMON_COLD_START` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DAEMON_COLD_START:()=>Yi" | R40 |
| `CLAUDE_CODE_DISABLE_AGENT_PROGRESS_SUMMARIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_AGENT_PROGRESS_SUMMARIES:()=>gr" | R22 |
| `CLAUDE_CODE_DISABLE_AGENT_VIEW` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_AGENT_VIEW:()=>yr" | R52 |
| `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS:()=>Jr" | R34 |
| `CLAUDE_CODE_DISABLE_BG_EXIT_HANDOFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BG_EXIT_HANDOFF:()=>re" | R34 |
| `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP:()=>gi" | R34 |
| `CLAUDE_CODE_DISABLE_BG_STABLE_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BG_STABLE_PATH:()=>ee" | R76 |
| `CLAUDE_CODE_DISABLE_CRON` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_CRON:()=>Le" | R73 |
| `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS:()=>ie" | R10 |
| `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND:()=>Qr" | R36 |
| `CLAUDE_CODE_DISABLE_MCP_TASKS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MCP_TASKS:()=>$r" | R36 |
| `CLAUDE_CODE_DISABLE_NESTED_CHAIN_IDLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_NESTED_CHAIN_IDLE:()=>ge" | R76 |
| `CLAUDE_CODE_DISABLE_NESTED_SESSION_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_NESTED_SESSION_ID:()=>gC" | R76 |
| `CLAUDE_CODE_DISABLE_PROACTIVITY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_PROACTIVITY:()=>Qe" | R75 |
| `CLAUDE_CODE_DISABLE_QUIET_BACKGROUND_WAIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_QUIET_BACKGROUND_WAIT:()=>$R" | R34 |
| `CLAUDE_CODE_DISABLE_SUBAGENT_HANDBACK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_SUBAGENT_HANDBACK:()=>kC" | R17 |
| `CLAUDE_CODE_DISABLE_SUBAGENT_NAMES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_SUBAGENT_NAMES:()=>jC" | R18 |
| `CLAUDE_CODE_DISABLE_WORKFLOWS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_WORKFLOWS:()=>as" | R67 |
| `CLAUDE_CODE_ENABLE_TASKS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_TASKS:()=>on" | R37 |
| `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS:()=>ZC" | R62 |
| `CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS:()=>JC" | R64 |
| `CLAUDE_CODE_FORK_SUBAGENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORK_SUBAGENT:()=>QC" | R11 |
| `CLAUDE_CODE_FORWARD_SUBAGENT_TEXT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORWARD_SUBAGENT_TEXT:()=>sD" | R76 |
| `CLAUDE_CODE_HARBOR_KITE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HARBOR_KITE:()=>en" | R76 |
| `CLAUDE_CODE_HARBOR_KITE_PACING_OFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HARBOR_KITE_PACING_OFF:()=>sn" | R76 |
| `CLAUDE_CODE_HOLD_REPORT_PARK_AT_INIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOLD_REPORT_PARK_AT_INIT:()=>sN" | R76 |
| `CLAUDE_CODE_LAZY_WORKTREE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LAZY_WORKTREE:()=>Ax" | R56 |
| `CLAUDE_CODE_LOOP_KEEPALIVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LOOP_KEEPALIVE:()=>sx" | R74 |
| `CLAUDE_CODE_LOOP_PERSISTENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LOOP_PERSISTENT:()=>nx" | R74 |
| `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS:()=>KN" | R23 |
| `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH:()=>WN" | R6 |
| `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS:()=>Kl" | R36 |
| `CLAUDE_CODE_MCP_TASK_ROUND_BACKGROUND_MS` | env-var | strings 2.1.358: "CLAUDE_CODE_MCP_TASK_ROUND_BACKGROUND_MS" | R36 |
| `CLAUDE_CODE_MESSAGING_TOKEN` | env-var | chunk-nve6b5rm.js: ".stringify({type:'auth',token:process.env.CLAUDE_CODE_MESSAGING_TOKEN})+'\\n'+JSON.stringify({type:'user',mes" | R76 |
| `CLAUDE_CODE_OWNER_TYPING_WAKE_AT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OWNER_TYPING_WAKE_AT:()=>eO" | R76 |
| `CLAUDE_CODE_PARKED_RUN_BEFORE_CLEAR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PARKED_RUN_BEFORE_CLEAR:()=>rN" | R76 |
| `CLAUDE_CODE_PARKED_STOP_RETIRES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PARKED_STOP_RETIRES:()=>EN" | R76 |
| `CLAUDE_CODE_POLL_EVENT_DECLARATIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POLL_EVENT_DECLARATIONS:()=>ND" | R35 |
| `CLAUDE_CODE_POLL_EVENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POLL_EVENTS:()=>xD" | R35 |
| `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS:()=>Oa" | R33 |
| `CLAUDE_CODE_PROACTIVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROACTIVE:()=>MD" | R75 |
| `CLAUDE_CODE_PROCESS_WRAPPER` | env-var | chunk-btpvrvbq.js: "var iN="CLAUDE_CODE_PROCESS_WRAPPER"" | R86 |
| `CLAUDE_CODE_QUEUED_NOTIFICATIONS_BY_POLL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUEUED_NOTIFICATIONS_BY_POLL:()=>lD" | R35 |
| `CLAUDE_CODE_RELAUNCH_FOLDERS_LEFT_OUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_FOLDERS_LEFT_OUT:()=>IU" | R76 |
| `CLAUDE_CODE_RELAUNCH_HOME_TRUST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_HOME_TRUST:()=>LU" | R76 |
| `CLAUDE_CODE_RELAUNCH_PROACTIVITY_BASELINE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_PROACTIVITY_BASELINE:()=>cU" | R76 |
| `CLAUDE_CODE_RELAUNCH_PROACTIVITY_DECIDED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_PROACTIVITY_DECIDED:()=>RU" | R76 |
| `CLAUDE_CODE_RELAUNCH_PROACTIVITY_EVER_ON` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_PROACTIVITY_EVER_ON:()=>pU" | R76 |
| `CLAUDE_CODE_RELAUNCH_PROACTIVITY_LEVEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_PROACTIVITY_LEVEL:()=>UU" | R76 |
| `CLAUDE_CODE_RELAUNCH_SEAT_LAUNCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_SEAT_LAUNCH:()=>xU" | R76 |
| `CLAUDE_CODE_REPO_CHECKOUTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REPO_CHECKOUTS:()=>mU" | R65 |
| `CLAUDE_CODE_SESSION_KIND` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_KIND:()=>VU" | R76 |
| `CLAUDE_CODE_SESSION_LOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_LOG:()=>K_" | R76 |
| `CLAUDE_CODE_SESSION_NAME` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_NAME:()=>wU" | R76 |
| `CLAUDE_CODE_SPAWN_TIMESTAMP_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SPAWN_TIMESTAMP_MS:()=>JN" | R76 |
| `CLAUDE_CODE_SPAWNED_BY_SERVER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SPAWNED_BY_SERVER:()=>_i" | R76 |
| `CLAUDE_CODE_SUBAGENT_CONFIG_WARNING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_CONFIG_WARNING:()=>Un" | R24 |
| `CLAUDE_CODE_SUBAGENT_EFFORT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_EFFORT:()=>MP" | R12 |
| `CLAUDE_CODE_SUBAGENT_HISTORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_HISTORY:()=>In" | R24 |
| `CLAUDE_CODE_SUBAGENT_MODEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_MODEL:()=>PP" | R12 |
| `CLAUDE_CODE_SUBAGENT_MODEL_FORCE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_MODEL_FORCE:()=>aP" | R12 |
| `CLAUDE_CODE_SUBAGENT_NO_SMALL_MODELS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_NO_SMALL_MODELS:()=>BP" | R12 |
| `CLAUDE_CODE_SUPERVISED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUPERVISED:()=>vx" | R76 |
| `CLAUDE_CODE_TASK_LIST_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TASK_LIST_ID:()=>nI" | R37 |
| `CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS:()=>el" | R62 |
| `CLAUDE_CODE_TMUX_PREFIX` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TMUX_PREFIX:()=>DI" | R53 |
| `CLAUDE_CODE_TMUX_PREFIX_CONFLICTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TMUX_PREFIX_CONFLICTS:()=>DN" | R53 |
| `CLAUDE_CODE_TMUX_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TMUX_SESSION:()=>OI" | R53 |
| `CLAUDE_CODE_WEBSOCKET_AUTH_FILE_DESCRIPTOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WEBSOCKET_AUTH_FILE_DESCRIPTOR:()=>Po" | R76 |
| `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS:()=>GO" | R66 |
| `CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS:()=>HO" | R66 |
| `CLAUDE_CODE_WORKFLOW_SIZE_WARNING_AGENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKFLOW_SIZE_WARNING_AGENTS:()=>uO" | R68 |
| `CLAUDE_CODE_WORKFLOW_SIZE_WARNING_TOKENS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKFLOW_SIZE_WARNING_TOKENS:()=>bO" | R68 |
| `CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL:()=>uP" | R66 |
| `CLAUDE_CODE_WORKFLOWS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKFLOWS:()=>Bs" | R67 |
| `CLAUDE_DISABLE_ADOPT` | env-var | chunk-gw03y702.js: "CLAUDE_DISABLE_ADOPT:()=>iO" | R76 |
| `CLAUDE_INTERNAL_ASSISTANT_TEAM_NAME` | env-var | chunk-gw03y702.js: "CLAUDE_INTERNAL_ASSISTANT_TEAM_NAME:()=>dI" | R76 |
| `CLAUDE_INTERNAL_SESSION_TASK_LIST_ID` | env-var | chunk-gw03y702.js: "CLAUDE_INTERNAL_SESSION_TASK_LIST_ID:()=>KI" | R76 |
| `CLAUDE_JOB_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_JOB_DIR:()=>WI" | R76 |
| `CLAUDE_PTY_HEARTBEAT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_PTY_HEARTBEAT_MS:()=>Ll" | R76 |
| `CLAUDE_PTY_HOST_EXEC` | env-var | chunk-gw03y702.js: "CLAUDE_PTY_HOST_EXEC:()=>yI" | R76 |
| `CLAUDE_PTY_HOST_NO_STABLE_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_PTY_HOST_NO_STABLE_PATH:()=>vI" | R76 |
| `CLAUDE_PTY_ORPHAN_CHECK_MS` | env-var | chunk-gw03y702.js: "CLAUDE_PTY_ORPHAN_CHECK_MS:()=>Tl" | R76 |
| `CLAUDE_PTY_RECORD` | env-var | chunk-gw03y702.js: "CLAUDE_PTY_RECORD:()=>W_" | R76 |
| `CLAUDE_RELAUNCH_SESSION_ADD_DIRS` | env-var | chunk-gw03y702.js: "CLAUDE_RELAUNCH_SESSION_ADD_DIRS:()=>VI" | R76 |
| `CLAUDE_STAGE_FILE_ROOT` | env-var | chunk-gw03y702.js: "CLAUDE_STAGE_FILE_ROOT:()=>Ei" | R65 |
| `CLAUDE_WORKFLOW_NAME_ONLY` | env-var | chunk-gw03y702.js: "CLAUDE_WORKFLOW_NAME_ONLY:()=>BO" | R72 |
| `ENABLE_SESSION_BACKGROUNDING` | env-var | chunk-gw03y702.js: "ENABLE_SESSION_BACKGROUNDING:()=>TA" | R76 |
| `PREFIX` | env-var | chunk-nve6b5rm.js: "let n=r.TERMUX_VERSION?r.PREFIX:void 0,s=n?H(n,"tmp"):"/tmp";return H(s,`cc-socks-${e}`" | R40 |
| `TERMUX_VERSION` | env-var | chunk-he6aan4z.js: "e=r.TERMUX_VERSION&&r.PREFIX?o(r.PREFIX,"tmp"):"/tmp";return o(e,`cc-daemon-${t}`,ot())" | R40 |
| `TMUX_PANE` | env-var | chunk-gw03y702.js: "TMUX_PANE:()=>bT" | R88 |
| `Agent` | tool | chunk-g998fret.js: "name:yt,searchHint:"delegate work to a subagent"" | R1 |
| `CronCreate` | tool | chunk-rz4hgjf2.js: "searchHint:"schedule a recurring or one-shot prompt"" | R73 |
| `CronDelete` | tool | chunk-5pzn55q5.js: "name:SC,searchHint:"cancel a scheduled cron job"" | R73 |
| `CronList` | tool | chunk-ct7s4x2p.js: "name:Wae,searchHint:"list active cron jobs"" | R73 |
| `EnterWorktree` | tool | chunk-706v46py.js: "name:Vb,get searchHint(){return" | R58 |
| `ExitWorktree` | tool | chunk-706v46py.js: "name:sU,searchHint:"exit a worktree session and return to the original directory"" | R58 |
| `GetTask` | tool | chunk-2zd4kac9.js: "var Kb="GetTask",SSd=". GetTask is not a tool you can call." | R38 |
| `ListAgents` | tool | chunk-k56wtb0k.js: "searchHint:"list agents you can SendMessage to"" | R18 |
| `McpTaskCheck` | tool | chunk-gdzqt2f5.js: "name:w1t,searchHint:"get the status of a background MCP task"" | R36 |
| `McpTaskResumePolling` | tool | chunk-4e1etxq9.js: "name:pro,searchHint:"resume tracking of a stopped background MCP task"" | R36 |
| `McpTaskShowQuestion` | tool | chunk-aq3250h6.js: "name:Ptn,searchHint:"show the user a background MCP task's question"" | R36 |
| `Monitor` | tool | chunk-pttehbb1.js: "searchHint:"watch, monitor, or keep an eye on a process/log/command" | R30 |
| `ObserverReport` | tool | chunk-1rt1r4f8.js: "ObserverReport" | R64 |
| `Poll` | tool | chunk-1bpw7cs3.js: "name:vr,searchHint:"wait for and receive queued harness events"" | R35 |
| `ScheduleWakeup` | tool | chunk-706v46py.js: "name:Na,searchHint:" | R74 |
| `SendFile` | tool | chunk-n5aqb1g2.js: "searchHint:"send files to another Claude Code session"" | R77 |
| `SendMessage` | tool | chunk-nkgzbsyw.js: "case"agent-live"", "case"agent-stopped"" | R19 |
| `SubagentHandback` | tool | chunk-dy1shxyf.js: "name:Qc,searchHint:"deliver your final report to the agent that spawned you"" | R17 |
| `TaskCreate` | tool | chunk-706v46py.js: "searchHint:"create a task in the task list"" | R37 |
| `TaskGet` | tool | chunk-706v46py.js: "searchHint:"retrieve a task by ID"" | R37 |
| `TaskList` | tool | chunk-706v46py.js: "searchHint:"list all tasks"" | R37 |
| `TaskStop` | tool | chunk-706v46py.js: "name:pa,searchHint:"kill a running background task"" | R29 |
| `TaskUpdate` | tool | chunk-706v46py.js: "searchHint:"update a task"" | R37 |
| `Workflow` | tool | chunk-8d7sd4x9.js: "searchHint:"orchestrate subagents with deterministic JavaScript workflow" | R66 |
| `Yield` | tool | chunk-4qvr4kvv.js: "name:Ux,registryToolId:"74224a41-954c-5992-a3f0-23e56c1ea4ce",searchHint:"wait for your background work"" | R87 |
| `Agent.cwd` | tool-input-key | chunk-g998fret.js: "cwd:n().optional().describe('Absolute path to run the agent in." | R1 |
| `Agent.description` | tool-input-key | chunk-g998fret.js: "u({description:n().describe(V6d),prompt:n().describe(K6d)" | R1 |
| `Agent.effort` | tool-input-key | chunk-g998fret.js: "effort:B(tl).optional().describe("Reasoning effort for this agent." | R12 |
| `Agent.isolation` | tool-input-key | chunk-g998fret.js: "isolation:B(["worktree","remote"]).optional().describe('Isolation mode." | R61 |
| `Agent.mode` | tool-input-key | chunk-g998fret.js: "mode:i6d().optional().describe("Deprecated; ignored. Subagents inherit the parent session's permission mode;" | R1 |
| `Agent.model` | tool-input-key | chunk-g998fret.js: "model:B(PXa).optional().describe(" | R12 |
| `Agent.name` | tool-input-key | chunk-g998fret.js: "let o=u({name:n().regex(N0d," | R19 |
| `Agent.prompt` | tool-input-key | chunk-g998fret.js: "prompt:n().describe(K6d),subagent_type:n().optional()" | R1 |
| `Agent.run_in_background` | tool-input-key | chunk-g998fret.js: "run_in_background:M().optional().describe("Agents run in the background by default;" | R3 |
| `Agent.subagent_type` | tool-input-key | chunk-g998fret.js: "subagent_type:n().optional().describe("The type of specialized agent to use for this task")" | R1 |
| `Agent.team_name` | tool-input-key | chunk-g998fret.js: "team_name:n().optional().describe("Deprecated; ignored. The session has a single implicit team.")" | R1 |
| `CronCreate.cron` | tool-input-key | chunk-rz4hgjf2.js: "cron:n().describe('Standard 5-field cron expression in local time:" | R73 |
| `CronCreate.durable` | tool-input-key | chunk-rz4hgjf2.js: ",durable:q0(M().optional())" | R73 |
| `CronCreate.prompt` | tool-input-key | chunk-rz4hgjf2.js: ",prompt:n().describe("The prompt to enqueue at each fire time.")" | R73 |
| `CronCreate.recurring` | tool-input-key | chunk-rz4hgjf2.js: ",recurring:q0(M().optional()).describe(" | R73 |
| `CronDelete.id` | tool-input-key | chunk-5pzn55q5.js: "Le({id:n().describe("Job ID returned by CronCreate.")})" | R73 |
| `EnterWorktree.name` | tool-input-key | chunk-706v46py.js: "po=f(()=>Le({name:n().superRefine(" | R58 |
| `EnterWorktree.path` | tool-input-key | chunk-706v46py.js: "path:n().optional().describe("Path to an existing worktree to switch into" | R58 |
| `ExitWorktree.action` | tool-input-key | chunk-706v46py.js: "yo=f(()=>Le({action:B(["keep","remove"]).describe(" | R58 |
| `ExitWorktree.discard_changes` | tool-input-key | chunk-706v46py.js: "discard_changes:M().optional().describe('Required true when action is" | R58 |
| `GetTask.taskId` | tool-input-key | chunk-706v46py.js: "_a=f(()=>Le({taskId:n().describe("The taskId from the result that moved the command to the background")" | R38 |
| `ListAgents.channel` | tool-input-key | chunk-k56wtb0k.js: "B=f(()=>Le({channel:n().max(256).optional().describe("Not available in this build; leave unset.")" | R18 |
| `ListAgents.cursor` | tool-input-key | chunk-k56wtb0k.js: "cursor:n().max(256).optional().describe("The cursor the last line of a long listing gave" | R18 |
| `ListAgents.q` | tool-input-key | chunk-k56wtb0k.js: "q:n().max(256).optional().describe("Not available in this build; leave unset.")" | R18 |
| `McpTaskCheck.task_id` | tool-input-key | chunk-gdzqt2f5.js: "E=f(()=>Le({task_id:n().describe("The id of the background task, the same as for TaskStop.")" | R36 |
| `McpTaskResumePolling.task_id` | tool-input-key | chunk-4e1etxq9.js: "m=f(()=>Le({task_id:n().describe("The id of the background MCP task, as its notification gave it.")" | R36 |
| `McpTaskShowQuestion.task_id` | tool-input-key | chunk-aq3250h6.js: "S=f(()=>Le({task_id:n().describe("The id of the background MCP task, as its notification gave it.")" | R36 |
| `Monitor.command` | tool-input-key | chunk-pttehbb1.js: "command:te().describe(ee)" | R30 |
| `Monitor.description` | tool-input-key | chunk-pttehbb1.js: "description:l,timeout_ms:c,persistent:h}=e" | R30 |
| `Monitor.persistent` | tool-input-key | chunk-pttehbb1.js: "persistent:M().optional().default(!1).describe(" | R30 |
| `Monitor.timeout_ms` | tool-input-key | chunk-pttehbb1.js: "timeout_ms:T().min(1000).optional().default(y2t).describe(" | R30 |
| `Monitor.ws` | tool-input-key | chunk-pttehbb1.js: "ws:Te().optional()" | R30 |
| `Monitor.ws.protocols` | tool-input-key | chunk-pttehbb1.js: "{url:x,protocols:S}=e.ws" | R30 |
| `Monitor.ws.url` | tool-input-key | chunk-pttehbb1.js: "{url:x,protocols:S}=e.ws;sEs(x)" | R30 |
| `ObserverReport.report` | tool-input-key | chunk-r8434nwf.js: "report:n().min(1).describe(" | R64 |
| `ScheduleWakeup.delaySeconds` | tool-input-key | chunk-706v46py.js: "Xi=f(()=>Le({delaySeconds:p7(T()).optional().describe("Seconds from now to wake up." | R74 |
| `ScheduleWakeup.noop` | tool-input-key | chunk-706v46py.js: "noop:M().optional().describe("true = nothing changed" | R74 |
| `ScheduleWakeup.prompt` | tool-input-key | chunk-706v46py.js: "The /loop input to fire on wake-up." | R74 |
| `ScheduleWakeup.reason` | tool-input-key | chunk-706v46py.js: "reason:n().optional().describe("One short sentence explaining the chosen delay." | R74 |
| `ScheduleWakeup.stop` | tool-input-key | chunk-706v46py.js: "stop:M().optional().describe("Set to true to end the dynamic loop immediately" | R74 |
| `SendFile.files` | tool-input-key | chunk-n5aqb1g2.js: "files:iu((e)=>typeof e==="string"?[e]:e,P(n()).min(1).max(Rce)).describe("File paths" | R77 |
| `SendFile.message` | tool-input-key | chunk-n5aqb1g2.js: "message:n().optional().describe("Optional short message delivered alongside the files")" | R77 |
| `SendFile.to` | tool-input-key | chunk-n5aqb1g2.js: "de=f(()=>Le({to:n().describe(" | R77 |
| `SendMessage.message` | tool-input-key | chunk-nkgzbsyw.js: ",message:s?Ys(bt).default(Rs):Ys()" | R19 |
| `SendMessage.notify_when_idle` | tool-input-key | chunk-nkgzbsyw.js: "notify_when_idle:q0(M().optional()).describe("Ask a session ON THIS MACHINE" | R20 |
| `SendMessage.options` | tool-input-key | chunk-nkgzbsyw.js: "options:iu((g)=>g??void 0,u({priority:" | R21 |
| `SendMessage.options.priority` | tool-input-key | chunk-nkgzbsyw.js: "priority:B(LKa).optional().describe("'now' interrupts the session's current turn" | R21 |
| `SendMessage.options.session_name` | tool-input-key | chunk-nkgzbsyw.js: "session_name:n().optional().describe(" | R21 |
| `SendMessage.summary` | tool-input-key | chunk-nkgzbsyw.js: "summary:n().max(b4n).optional()" | R19 |
| `SendMessage.to` | tool-input-key | chunk-nkgzbsyw.js: "return u({to:n().regex(ks,"must be a single-line recipient name or address")" | R19 |
| `SubagentHandback.message` | tool-input-key | chunk-dy1shxyf.js: "aa=f(()=>u({message:n().describe("Your full report for your caller")" | R17 |
| `TaskCreate.activeForm` | tool-input-key | chunk-706v46py.js: "description:n().describe("What needs to be done"),activeForm:n().optional()" | R37 |
| `TaskCreate.description` | tool-input-key | chunk-706v46py.js: "ns=f(()=>Le({subject:n().describe("A brief title for the task"),description:n().describe("What needs to be done")" | R37 |
| `TaskCreate.metadata` | tool-input-key | chunk-706v46py.js: "metadata:Te(n(),ce()).optional().describe("Arbitrary metadata to attach to the task")" | R37 |
| `TaskCreate.subject` | tool-input-key | chunk-706v46py.js: "ns=f(()=>Le({subject:n().describe("A brief title for the task")" | R37 |
| `TaskGet.taskId` | tool-input-key | chunk-706v46py.js: "hl=f(()=>Le({taskId:n().describe("The ID of the task to retrieve")" | R37 |
| `TaskStop.shell_id` | tool-input-key | chunk-706v46py.js: "shell_id:n().optional().describe("Deprecated: use task_id instead")" | R29 |
| `TaskStop.task_id` | tool-input-key | chunk-706v46py.js: "hr=f(()=>Le({task_id:n().optional().describe("The ID of the background task to stop." | R29 |
| `TaskUpdate.activeForm` | tool-input-key | chunk-706v46py.js: "description:n().optional().describe("New description for the task"),activeForm:n()" | R37 |
| `TaskUpdate.addBlockedBy` | tool-input-key | chunk-706v46py.js: "addBlockedBy:P(n()).optional().describe("Task IDs that block this task")" | R37 |
| `TaskUpdate.addBlocks` | tool-input-key | chunk-706v46py.js: "addBlocks:P(n()).optional().describe("Task IDs that this task blocks")" | R37 |
| `TaskUpdate.description` | tool-input-key | chunk-706v46py.js: "description:n().optional().describe("New description for the task")" | R37 |
| `TaskUpdate.metadata` | tool-input-key | chunk-706v46py.js: "metadata:Te(n(),ce()).optional().describe("Metadata keys to merge into the task." | R37 |
| `TaskUpdate.owner` | tool-input-key | chunk-706v46py.js: "owner:n().optional().describe("New owner for the task")" | R37 |
| `TaskUpdate.status` | tool-input-key | chunk-706v46py.js: "status:e.optional().describe("New status for the task")" | R37 |
| `TaskUpdate.subject` | tool-input-key | chunk-706v46py.js: "subject:n().optional().describe("New subject for the task")" | R37 |
| `TaskUpdate.taskId` | tool-input-key | chunk-706v46py.js: "return Le({taskId:n().describe("The ID of the task to update")" | R37 |
| `Workflow.args` | tool-input-key | chunk-8d7sd4x9.js: "args:ce().optional().describe("Optional input value exposed" | R66 |
| `Workflow.description` | tool-input-key | chunk-8d7sd4x9.js: "description:n().optional().describe("Ignored \u2014 set the workflow description in the script" | R66 |
| `Workflow.name` | tool-input-key | chunk-8d7sd4x9.js: "optional().describe("Name of a predefined workflow (built-in or from .claude/workflows/)." | R66 |
| `Workflow.resumeFromRunId` | tool-input-key | chunk-8d7sd4x9.js: "resumeFromRunId:n().regex(Vht).optional()" | R66 |
| `Workflow.script` | tool-input-key | chunk-8d7sd4x9.js: "Fe=f(()=>Le({script:n().max(qP).refine(iH,Ae).optional().describe("Self-contained workflow script." | R66 |
| `Workflow.scriptPath` | tool-input-key | chunk-8d7sd4x9.js: "scriptPath:n().refine((e)=>Uk(e)===e" | R66 |
| `Workflow.title` | tool-input-key | chunk-8d7sd4x9.js: "title:n().optional().describe("Ignored \u2014 set the workflow title" | R66 |
| `.worktreeinclude` | other | chunk-nxp9v23a.js: "tt(A(e,".worktreeinclude"),"utf-8")" | R81 |
| `<task-notification>` | other | chunk-ct0ywn12.js: "gets no <task-notification> message for this turn." | R27 |
| `[exited with code` | other | chunk-kcay3hjs.js: "[exited with code ${N}]" | R27 |
| `Async agent launched successfully.` | other | chunk-g998fret.js: "Async agent launched successfully. (This tool result is interna" | R3 |
| `background agents launched` | other | chunk-d6s07s7y.js: "" background agents launched"" | R5 |
| `Background agents stopped` | other | chunk-d6s07s7y.js: "text:"Background agents stopped"" | R7 |
| `Background this session?` | other | strings 2.1.358: "Background this session?" | R49 |
| `backgrounded \xB7` | other | chunk-06334fgv.js: "backgrounded \xB7 ${He.cyan(e)}" | R39 |
| `Backgrounded agent` | other | chunk-d6s07s7y.js: ""Fetching in background":"Backgrounded agent"" | R4 |
| `claude-code-guide` | other | chunk-apeq4vjx.js: "YSa="claude-code-guide"" | R10 |
| `cli-bg-dispatch` | other | chunk-06334fgv.js: "C=_No("cli-bg-dispatch")" | R55 |
| `daemon.lock` | other | chunk-12bxz8as.js: "var D="daemon.lock"" | R40 |
| `deep-research` | other | chunk-5zsab5k8.js: "e="deep-research"" | R79 |
| `[dynamic workflow]` | other | chunk-g2z69syr.js: "kind:"workflow"" and tests/fixtures/discovery/slash-menu-120x40.json, `menu.entries` | R80 |
| `didn't finish before the previous session ended` | other | strings 2.1.358: "didn't finish before the previous session ended" | R85 |
| `Explore` | other | chunk-apeq4vjx.js: "agentType:"Explore"" | R10 |
| `general-purpose` | other | chunk-apeq4vjx.js: "agentType:"general-purpose"" | R10 |
| `is already running in the background, so this started a copy` | other | chunk-06334fgv.js: "is already running in the background, so this started a copy" | R47 |
| `isn't available in agent view. Open a session and run it there` | other | chunk-d49htyb6.js: "isn't available in agent view. Open a session and run it there" | R42 |
| `kill` | other | chunk-sk23fbq3.js: "new ekt("stop").alias("kill")" | R45 |
| `Monitor started` | other | chunk-pttehbb1.js: "Monitor started" | R30 |
| `No session matching '` | other | chunk-06334fgv.js: "No session matching '${e}'. Run 'claude agents'" | R45 |
| `Plan` | other | chunk-apeq4vjx.js: "agentType:"Plan"" | R10 |
| `rm --discard-unpushed` | other | chunk-06334fgv.js: "Usage: claude rm <id> [--discard-unpushed <commit>@<worktree-id>]" | R46 |
| `rm --force-remove-worktree` | other | chunk-06334fgv.js: "[--force-remove-worktree <worktree-id>]" | R46 |
| `send a prompt to start` | other | chunk-fhsb242g.js: "LA="send a prompt to start"" | R47 |
| `spawnDepth` | other | chunk-2nx44caz.js: "spawnDepth" | R6 |
| `statusline-setup` | other | chunk-apeq4vjx.js: "agentType:"statusline-setup"" | R10 |
| `Subagent hand-back` | other | chunk-7pst6nva.js: "Subagent hand-back enforcement failed" | R2 |
| `The background service isn't running.` | other | chunk-06334fgv.js: "The background service isn't running." | R40 |
| `The user stopped these background tasks before the restart:` | other | strings 2.1.358: "The user stopped these background tasks before the restart:" | R85 |
| `tmux session: ` | other | chunk-95501bc6.js: "tmux session:" | R53 |
| `Too short. Describe the task` | other | chunk-d49htyb6.js: "S.setHint("Too short. Describe the task")" | R42 |
| `Waiting for session to redraw` | other | chunk-1wrt1neb.js: "Waiting for session to redraw" | R4 |
| `Waking session` | other | chunk-06334fgv.js: "Waking session ${i}" | R44 |

## Completeness

Searched, on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F12 takes 15 root options of `chunk-ht86dyvc.js` (sub-agents, teammates, background Sessions, worktrees, tmux, proactivity), the 19 options of `agents` and `respawn --all`. The options of `rm` are written in its usage line, not registered, and are listed as `other` items. `--forward-subagent-text` stays F01's, `--task-budget` F05's, the `--append-subagent-system-prompt` options F07's, and `--plan-mode-required`, a teammate option whose effect is plan mode, F08's (f08/R28).
- `subcommand`: 77 `.command(` lines and the `new ekt(` lines of `chunk-sk23fbq3.js`. F12 takes `agents`, `attach`, `logs`, `stop` (alias `kill`), `respawn` and `rm`.
- `slash-command`: 101 names. The 2026-12-21 review also traced the generated command `/deep-research` through `getWorkflowCommands` and the bundled name through `initBundledWorkflows` (R79). The menu tag shared by commands from `getWorkflowCommands` is an `other` item (R80). F12 takes `/agents`, `/background`, `/daemon`, `/list-agents`, `/stop`, `/subtask`, `/tasks`, `/workflows` and `/workflow-launch-exec`. `/__remote-workflow` is F14's (run notes, 2026-12-18 02:50), `/fork` is F06's (spec D12), `/focus` F02's, and `/passes` and `/team-onboarding` F14's; the aliases `/bg`, `/bashes` and `/peers` are F03's `other` items.
- `keybinding-action`: 178 strings. None is F12's: `task:background`, `chat:killAgents` and the `agents:*` actions are F02's.
- `setting-key`: 237 members. F12 takes 14 top-level keys and the 5 nested keys of `worktree`. The plugin manifest members `agents`, `workflows` and `monitors` are F10's, and `remoteMessageReceipts` is F14's.
- `env-var`: 1427 registry names and 390 `process.env` names, 1547 distinct. F12 takes the 99 names of spec D11; 40 of them are the internal handoff names of R76. `AI_AGENT` (F08), `CLAUDE_CODE_ENABLE_BACKGROUND_PLUGIN_REFRESH` (F10), `CLAUDE_CODE_FORWARD_SUBAGENT_TEXT` (F01), `CLAUDE_CODE_HOLD_REPORT_PARK_AT_INIT` (F14) and `CLAUDE_SSH_DAEMON_CHILD` (F13) matched the filter and belong to other families, as do the names of cloud, bridge, host, gateway and self-hosted runners (`CCR_*`, `CLAUDE_BRIDGE*`, `CLAUDE_CODE_HOST_*`, `SELF_HOSTED_*`, `CLAUDE_REMOTE_WORKFLOW*` and the others). Ticket 41 of f02-terminal-interaction (2026-12-20) moved `TERMUX_VERSION` and `PREFIX` from the root exclusion table here, under R40: with both set (Termux), the background service's `cc-daemon-<uid>` folder (`chunk-he6aan4z.js`) and the Session sockets' `cc-socks-<uid>` folder (`chunk-nve6b5rm.js`) are made under `$PREFIX/tmp` in place of `/tmp`. The other read of `TERMUX_VERSION`, a list of names in `chunk-ernp9c8m.js` beside `TMPDIR` and `XDG_RUNTIME_DIR`, is the same variable and has no row of its own.
- `hook-event`: 35 names. None is F12's: `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `TeammateIdle`, `WorktreeCreate` and `WorktreeRemove` are F10's.
- `tool`: 52 files and 93 definitions. F12 takes 25 tools including ObserverReport, identified in the observer instructions in `chunk-1rt1r4f8.js`. The `searchHint:"` search misses EnterWorktree (a getter) and ScheduleWakeup (a template literal), which were read in `chunk-706v46py.js`; SubagentHandback has a second definition in `chunk-r8434nwf.js`. GetTask is registered disabled (R38). ReadNotifications, RemoteTrigger and the cloud tools are F14's, and TodoWrite is F08's.
- `tool-input-key`: read from each F12 tool's input schema in its chunk; 74 keys, nested keys dotted. ObserverReport is offered to an observer alone, so its one key was read from `chunk-r8434nwf.js` and measured by ticket 28. Yield and Poll have empty input schemas.
- `message-subtype`: 87 items. None is F12's: the task records are F01's (f01/R32).
- `control-subtype`: 111 and 177. None is F12's; they belong to F11.
- `other`: the launch, service and command strings of background Sessions, the built-in agent type names, the background agent rows and the output file's end line, read in the chunks named in their rows.

Up to 2.1.358, on 2027-01-01 (product-parity/D50): the changelog entries of the family were read, and its names were searched in the strings of the two executables. That added the variables `CLAUDE_AGENTS_SELECT_STILL_RUNNING` (R76) and `CLAUDE_CODE_MCP_TASK_ROUND_BACKGROUND_MS` (R36), which no text explains, and the texts of R85. The same reading found items of 2.1.337 that no row held: `.worktreeinclude`, `defaultToAgentsView`, `leftArrowOpensAgents`, `CLAUDE_CODE_PROCESS_WRAPPER` and two texts of the agent view's composer. The two keys of the agent view are kept in the user's state file and are no members of the settings schema, so the search for `setting-key` does not print them. Every name of this list was found in the strings of 2.1.358 or is joined at run time there, as `[dynamic workflow]` is; those count as unchanged.

Not reached:

- The bundled `/loop`, `/schedule` and `/batch` commands are registered through a helper that the slash-command search does not list; `/loop` is reached only through ScheduleWakeup (R74), and `/schedule` is F14's cloud routines.
- The env-var names that the filter of spec D11 did not select were not read one by one. A name whose effect is F12's but whose name does not show it is left to the family that reads it.
- The front-matter keys of agent files (`tools`, `disallowedTools`, `model` and the others) were not listed: they are F10's contributions, and R13 cites `disallowedTools` only as evidence.
- The keys of the Agent tool's output and of the task records were not listed one by one; the fixtures under `fixtures/background/` record them where they are measured.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 31 rows here (1 `option`, 2 `slash-command`, 1 `setting-key`, 27 `env-var`) under R20, R40, R65, R74, R76, R78. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
