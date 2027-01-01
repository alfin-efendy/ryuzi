# Surface: F14 Hosted capabilities

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F14, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--attach-serve` | option | chunk-ht86dyvc.js: "("--attach-serve <session_id>","Attach a serve-only helper to a bound cloud sess" | R8 |
| `--chrome` | option | chunk-ht86dyvc.js: "("--chrome","Turn on Claude in Chrome").option("--no-chrome","Turn off Claude in" | R24 |
| `--cloud` | option | chunk-ht86dyvc.js: "("--cloud [description" | R2 |
| `--correlation-id` | option | chunk-ht86dyvc.js: "("--correlation-id <id>","Opaque id echoed back to the environment orchestrator" | R2 |
| `--environment` | option | chunk-ht86dyvc.js: "("--environment <environment_id>","Create a new cloud session that runs on the g" | R2 |
| `--file` | option | chunk-ht86dyvc.js: "("--file <specs...>","Files to download at startup. Format: file_id:relative_pat" | R31 |
| `--forward-home-settings` | option | chunk-ht86dyvc.js: "("--forward-home-settings <true" | R2 |
| `--hold-repository-while-parked` | option | chunk-ht86dyvc.js: "new wi("--hold-repository-while-parked","Sent by a host on a spare that names a --project-config-root. This bu" | R7 |
| `--metadata` | option | chunk-ht86dyvc.js: "("--metadata <key=value>","Label the session for the script that starts its mach" | R2 |
| `--no-chrome` | option | chunk-ht86dyvc.js: "("--no-chrome","Turn off Claude in Chrome").option("--file <specs...>","Files to" | R24 |
| `--on-branch` | option | chunk-ht86dyvc.js: "("--on-branch <branch>","Work directly on <branch> in the session (check out and" | R2 |
| `--pool` | option | chunk-ht86dyvc.js: "("--pool <pool_id>","Deprecated alias for --environment").hideHelp()),o.addOptio" | R2 |
| `--rc` | option | chunk-ht86dyvc.js: "("--rc [name]","Alias for --remote-control").argParser((w)=>w" | R1 |
| `--ref` | option | chunk-ht86dyvc.js: "("--ref <ref>","Branch, tag, or SHA to check out in the session; defaults" | R2 |
| `--remote` | option | chunk-ht86dyvc.js: "("--remote [description" | R2 |
| `--remote-control` | option | chunk-ht86dyvc.js: "("--remote-control [name]","Start an interactive session with Remote Control ena" | R1 |
| `--remote-control-session-name-prefix` | option | chunk-ht86dyvc.js: "("--remote-control-session-name-prefix <prefix>","Prefix for auto-generated Remo" | R1 |
| `--runner-declares` | option | chunk-ht86dyvc.js: "new wi("--runner-declares <names>").hideHelp().argParser((w)=>{if(!M&&Rf()&&!GUe()&&w.split(",").includes(" | R7 |
| `--teleport` | option | chunk-ht86dyvc.js: "("--teleport [session]","Resume a teleport session, optionally specify session I" | R4 |
| `--tree-ready-file` | option | chunk-ht86dyvc.js: "new wi("--tree-ready-file <file>",'Sent by a host that is still writing the working directory, a new" | R7 |
| `--watch-artifact` | option | chunk-ht86dyvc.js: "("--watch-artifact <artifact>","Watch a Claude artifact (id or URL) in this sess" | R16 |
| `--watch-artifact-no-autoreact` | option | chunk-ht86dyvc.js: "("--watch-artifact-no-autoreact <artifact>").hideHelp()).addOption(new wi("--pre" | R16 |
| `--workload` | option | chunk-ht86dyvc.js: "new wi("--workload <tag>","Workload tag for billing-header attribution (cc_workload). Process-scope" | R43 |
| `design-login --json` | option | chunk-gj0z18zb.js: "requiredOption("--json","Write JSON lines to stdout").option("--status","Report" | R41 |
| `design-login --status` | option | chunk-gj0z18zb.js: "option("--status","Report whether design-system access is authorized, and exit")" | R41 |
| `edit-chrome-settings --json` | option | chunk-gj0z18zb.js: "requiredOption("--json","Read the edit as JSON from stdin").action(u(async(r)=>{" | R24 |
| `gateway --check` | option | chunk-sk23fbq3.js: "option("--check <checks...>","Run these checks (comma or space-separated) and ex" | R15 |
| `gateway --config` | option | chunk-sk23fbq3.js: "requiredOption("--config <path>","Path to gateway YAML config").option("--check" | R15 |
| `ultrareview --json` | option | chunk-sk23fbq3.js: "option("--json","Print the raw bugs.json payload instead of formatted findings")" | R13 |
| `ultrareview --list` | option | chunk-sk23fbq3.js: "new wi("--list <file>").hideHelp()).addOption(new wi("--output <file>").hideHelp" | R13 |
| `ultrareview --max-cost` | option | chunk-sk23fbq3.js: "new wi("--max-cost <dollars>").hideHelp()).addOption(new wi("--review-md <file>" | R13 |
| `ultrareview --no-post` | option | chunk-sk23fbq3.js: "option("--no-post","Don't post the findings to the PR (the default)").option("--" | R13 |
| `ultrareview --output` | option | chunk-sk23fbq3.js: "new wi("--output <file>").hideHelp()).addOption(new wi("--max-cost <dollars>").h" | R13 |
| `ultrareview --post` | option | chunk-sk23fbq3.js: "option("--post","Post the finished review's findings to the PR as you (PR target" | R13 |
| `ultrareview --review-md` | option | chunk-sk23fbq3.js: "new wi("--review-md <file>").hideHelp()).action(b(async(_,A,R,I,j)=>{let{ultrare" | R13 |
| `ultrareview --timeout` | option | chunk-sk23fbq3.js: "option("--timeout <minutes>","Maximum minutes to wait for the review to finish (" | R13 |
| `ultrareview --trust-workspace` | option | chunk-sk23fbq3.js: "option("--trust-workspace","Trust the current folder for this run only, without" | R13 |
| `design-login` | subcommand | chunk-gj0z18zb.js: ".command("design-login",{hidden:!0}).allowExcessArguments(!1).description("Run the Claude" | R41 |
| `edit-chrome-settings` | subcommand | chunk-gj0z18zb.js: ".command("edit-chrome-settings",{hidden:!0}).allowExcessArguments(!1).description("Apply o" | R24 |
| `gateway` | subcommand | chunk-sk23fbq3.js: ".command("gateway").description("Run the enterprise auth/telemetry gateway").requiredOptio" | R15 |
| `remote-control` | subcommand | chunk-sk23fbq3.js: ".command("remote-control",{hidden:!0}).alias("rc").description("Control local sessions fro" | R1 |
| `remote-control-only-plugins` | subcommand | chunk-sk23fbq3.js: ".command("remote-control-only-plugins",{hidden:!0}).argument("<plugins...>").action(b(asyn" | R1 |
| `ultrareview` | subcommand | chunk-sk23fbq3.js: ".command("ultrareview [target]").usage("[target] [options]").description("Run a cloud-host" | R13 |
| `/__remote-workflow` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"__remote-workflow",description:"Run the workflow script deliv" | R10 |
| `/access` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"access",description:"View the verification programs your" | R39 |
| `/artifact-capabilities` | slash-command | chunk-4fq0bqww.js: ""artifact-capabilities":["subscription","nonessentialTraffic"],"artifact-diagrammin" | R16 |
| `/artifact-design` | slash-command | chunk-n9vwwz42.js: ""artifact-design",BWn="artifact-diagramming",JL="artifact-capabilities",jzd="" | R16 |
| `/artifact-diagramming` | slash-command | chunk-2zmtbxr0.js: ""artifact-diagramming","batch","claude-code-docs","code-review","commit","dataviz"" | R16 |
| `/artifacts` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"artifacts",aliases:[],description:"Browse your published" | R16 |
| `/autofix-pr` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"autofix-pr",description:"Monitor and autofix any issues w" | R14 |
| `/bug` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"bug",description:"Report a bug or share your session",arg" | R28 |
| `/chrome` | slash-command | chunk-apeq4vjx.js: "name:"chrome",description:"Open Claude in Chrome settings",availability:["claude" | R24 |
| `/claude-in-chrome` | slash-command | chunk-q28p4etq.js: "name:"claude-in-chrome",menuDescription:"Let Claude browse and interact with pag" | R24 |
| `/cloud-plugins` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"cloud-plugins",description:"Choose whether cloud sessions" | R3 |
| `/design` | slash-command | chunk-g2a83azm.js: "name:"design",intent:"design",typeTitle:"Design",policyKey:"allow_cobalt_plinth" | R16 |
| `/design-consent` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"design-consent",description:"Grant Claude agent access to you" | R36 |
| `/design-login` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"design-login",description:"Authorize design-system access" | R36 |
| `/design-revoke` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"design-revoke",description:"Revoke Claude agent access to you" | R36 |
| `/design-sync` | slash-command | chunk-4fq0bqww.js: ""design-sync":["anthropicApi","nonessentialTraffic"],desktop:["subscripti" | R16 |
| `/feedback` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"feedback",description:"Send feedback to Anthropic or repo" | R28 |
| `/install-github-app` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"install-github-app",description:"Set up Claude GitHub Act" | R35 |
| `/install-slack-app` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"install-slack-app",description:"Install the Claude Slack app" | R35 |
| `/mobile` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"mobile",aliases:["ios","android"],description:"Show QR co" | R25 |
| `/passes` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"passes",get description(){if(ean())return"Share a free we" | R34 |
| `/privacy-settings` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"privacy-settings",description:"View and update your priva" | R33 |
| `/project` | slash-command | chunk-apeq4vjx.js: "name:"project",description:"Set the claude.ai Project for this session's usage reports",argumentHint:"[P" | R43 |
| `/radio` | slash-command | chunk-apeq4vjx.js: "Yvt({name:"radio",description:"Listen to Claude FM lo-fi radio"}),...s5?[s5]:[]," | R37 |
| `/remote-control` | slash-command | chunk-r389hf3y.js: "type:"local-jsx",name:"remote-control",aliases:["rc"],get description(){return I" | R1 |
| `/remote-env` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"remote-env",description:"Choose the default environment f" | R2 |
| `/schedule` | slash-command | chunk-949tvmgd.js: "name:"schedule",aliases:["routines"],description:"Create and manage scheduled tasks that run in the cloud" | R12 |
| `/session` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"session",aliases:["remote"],description:"Show cloud sessi" | R3 |
| `/slides` | slash-command | chunk-g2a83azm.js: "u={name:pfs,intent:"slides",typeTitle:"Slides",policyKey:"allow_cobalt_plinth_ju" | R16 |
| `/stickers` | slash-command | chunk-apeq4vjx.js: "Yvt({name:"stickers",description:"Check Claude Code sticker availability"}),j1e," | R37 |
| `/team-onboarding` | slash-command | chunk-apeq4vjx.js: "name:"team-onboarding",description:"Help teammates ramp on Claude Code with a guide from your usage",get allow" | R20 |
| `/teleport` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"teleport",get description(){return"Resume a cloud session" | R4 |
| `/ultraplan` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"ultraplan",get description(){return" | R40 |
| `/ultrareview` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"ultrareview",get description(){return aYn()},isEnabled:()" | R13 |
| `/use-case` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"use-case",description:"Choose the Life Sciences use case" | R39 |
| `/voice` | slash-command | chunk-apeq4vjx.js: "type:"local",name:"voice",description:"Toggle voice mode",argumentHint:"[hold" | R27 |
| `/web-setup` | slash-command | chunk-hj4h3m2c.js: "type:"local-jsx",name:"web-setup",description:"Set up cloud sessions with your G" | R5 |
| `allowClaudeInChromeWithManagedMcp` | setting-key | chunk-w5hzhzjk.js: "allowClaudeInChromeWithManagedMcp:()=>M().optional().describe("When true (and s" | R24 |
| `allowedAdminConsoleOrgUUIDs` | setting-key | chunk-w5hzhzjk.js: "allowedAdminConsoleOrgUUIDs:()=>ct([n(),P(n())]).optional().describe("@internal" | R30 |
| `allowNestedModelAccessUnderForceLogin` | setting-key | chunk-w5hzhzjk.js: ",allowNestedModelAccessUnderForceLogin:()=>M().optional().describe("Self-hosted runner hosts only. Set to true" | R7 |
| `attributionProject` | setting-key | chunk-w5hzhzjk.js: ",attributionProject:()=>n().optional().describe(The claude.ai Project this session names for your organization" | R43 |
| `attributionProjectPolicy` | setting-key | chunk-w5hzhzjk.js: ",attributionProjectPolicy:()=>u({default:n().optional().describe('The Project used when neither CLAUDE_CODE_AT" | R43 |
| `autoUploadSessions` | setting-key | chunk-w5hzhzjk.js: "autoUploadSessions:()=>M().optional().describe("Mirror local sessions to claude" | R6 |
| `disableArtifact` | setting-key | chunk-w5hzhzjk.js: "disableArtifact:()=>M().optional().describe("Deprecated: use enableArtifact: fa" | R16 |
| `disableRemoteControl` | setting-key | chunk-w5hzhzjk.js: "disableRemoteControl:()=>M().optional().describe("Disable Remote Control (claud" | R1 |
| `disableReplyCheck` | setting-key | chunk-w5hzhzjk.js: ",disableReplyCheck:()=>M().optional().describe("Disable the reply check in Claude Tag sessions on a self-hoste" | R7 |
| `enableArtifact` | setting-key | chunk-w5hzhzjk.js: "enableArtifact:()=>M().optional().describe("Turn Artifacts on or off. Off in an" | R16 |
| `feedbackDrafts` | setting-key | chunk-w5hzhzjk.js: "feedbackDrafts:()=>B(["notify","quiet","off"]).optional().describe('Model-draft" | R29 |
| `gatewayInternalNetworks` | setting-key | chunk-w5hzhzjk.js: ",gatewayInternalNetworks:()=>P(n()).optional().catch([uUi]).meta({default:void 0}).describe("IPv4 CIDR blocks " | R15 |
| `otelHeadersHelper` | setting-key | chunk-w5hzhzjk.js: "otelHeadersHelper:()=>n().optional().describe("Path to a script that outputs Op" | R32 |
| `remote` | setting-key | chunk-w5hzhzjk.js: "remote:()=>u({defaultEnvironmentId:n().optional().describe("Default environment" | R2 |
| `remoteControl` | setting-key | chunk-w5hzhzjk.js: "remoteControl:()=>u({shareHostProfile:B(t9t).optional().catch(void 0).describe(" | R1 |
| `remoteControlAtStartup` | setting-key | chunk-w5hzhzjk.js: "remoteControlAtStartup:()=>M().optional().describe("Start Remote Control bridge" | R1 |
| `remoteMessageReceipts` | setting-key | chunk-w5hzhzjk.js: "remoteMessageReceipts:()=>B(["on","always","off"]).optional().catch(void 0).des" | R9 |
| `remoteTools` | setting-key | chunk-w5hzhzjk.js: "remoteTools:()=>u({allowUnattendedServing:M().optional().describe("@internal Wh" | R8 |
| `responseComparisonEnabled` | setting-key | chunk-w5hzhzjk.js: ",responseComparisonEnabled:()=>M().optional().describe("@internal Set to false to stop Claude Code from showin" | R38 |
| `syncClaudeAiPlugins` | setting-key | chunk-w5hzhzjk.js: "syncClaudeAiPlugins:()=>M().optional().describe("Set to false to turn off synci" | R21 |
| `syncClaudeAiSkills` | setting-key | chunk-w5hzhzjk.js: "syncClaudeAiSkills:()=>M().optional().describe("Set to false to turn off syncin" | R21 |
| `voice` | setting-key | chunk-w5hzhzjk.js: "voice:()=>u({enabled:M().optional(),mode:B(["hold","tap"]).optional().describe(" | R27 |
| `ANT_CLAUDE_CODE_METRICS_ENDPOINT` | env-var | chunk-gw03y702.js: "ANT_CLAUDE_CODE_METRICS_ENDPOINT:()=>gt" | R38 |
| `ANT_OTEL_EXPORTER_OTLP_ENDPOINT` | env-var | chunk-gw03y702.js: "ANT_OTEL_EXPORTER_OTLP_ENDPOINT:()=>mt" | R38 |
| `ANT_OTEL_EXPORTER_OTLP_HEADERS` | env-var | chunk-gw03y702.js: "ANT_OTEL_EXPORTER_OTLP_HEADERS:()=>Ft" | R38 |
| `ANT_OTEL_EXPORTER_OTLP_PROTOCOL` | env-var | chunk-gw03y702.js: "ANT_OTEL_EXPORTER_OTLP_PROTOCOL:()=>dt" | R38 |
| `ANT_OTEL_LOGS_EXPORTER` | env-var | chunk-gw03y702.js: "ANT_OTEL_LOGS_EXPORTER:()=>ft" | R38 |
| `ANT_OTEL_METRICS_EXPORTER` | env-var | chunk-gw03y702.js: "ANT_OTEL_METRICS_EXPORTER:()=>Kt" | R38 |
| `ANT_OTEL_RESOURCE_ATTRIBUTES` | env-var | chunk-gw03y702.js: "ANT_OTEL_RESOURCE_ATTRIBUTES:()=>Yt" | R38 |
| `ANT_OTEL_TRACES_EXPORTER` | env-var | chunk-gw03y702.js: "ANT_OTEL_TRACES_EXPORTER:()=>Wt" | R38 |
| `APP_URL` | env-var | chunk-gw03y702.js: "APP_URL:()=>nc" | R38 |
| `AUTOMODE_DECISION_LOG` | env-var | chunk-apeq4vjx.js: "logPath===void 0)this.logPath=process.env.AUTOMODE_DECISION_LOG==="1"?R1r(ue(),".automode_decisions.jso" | R38 |
| `AWS_EXECUTION_ENV` | env-var | chunk-gw03y702.js: "AWS_EXECUTION_ENV:()=>XS" | R38 |
| `AWS_LAMBDA_FUNCTION_NAME` | env-var | chunk-gw03y702.js: "AWS_LAMBDA_FUNCTION_NAME:()=>hS" | R38 |
| `BETA_TRACING_ENDPOINT` | env-var | chunk-gw03y702.js: "BETA_TRACING_ENDPOINT:()=>yt" | R38 |
| `BUGHUNTER_DEV_BUNDLE_B64` | env-var | chunk-d2xcvc9a.js: "process.env.BUGHUNTER_DEV_BUNDLE_B64&&{BUGHUNTER_DEV_BUNDLE_" | R13 |
| `BUGHUNTER_FLEET_SIZE` | env-var | chunk-zq5ajjkk.js: "process.env.BUGHUNTER_FLEET_SIZE;return!1}async function yxc" | R13 |
| `C9_PID` | env-var | chunk-gw03y702.js: "rn"gcp-cloud-workstations";if(process.env.C9_PIDprocess.env.C9_USER)return"aws-cloud9"" | R38 |
| `C9_USER` | env-var | chunk-gw03y702.js: "tions";if(process.env.C9_PIDprocess.env.C9_USER)return"aws-cloud9";if(process.env.REPL_" | R38 |
| `CCR_AGENT_PROXY_CA_CERT_B64` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_CA_CERT_B64:()=>bB" | R3 |
| `CCR_AGENT_PROXY_CA_WATCH_ENABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_CA_WATCH_ENABLED:()=>HB" | R3 |
| `CCR_AGENT_PROXY_CONNECTION_LIMITS_DISABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_CONNECTION_LIMITS_DISABLED:()=>xB" | R3 |
| `CCR_AGENT_PROXY_ENABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_ENABLED:()=>OB" | R3 |
| `CCR_AGENT_PROXY_FRAME_HOSTS` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_FRAME_HOSTS:()=>FB" | R3 |
| `CCR_AGENT_PROXY_INCLUDE_HOSTS` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_INCLUDE_HOSTS:()=>pB" | R3 |
| `CCR_AGENT_PROXY_JAVA_STORE_DIRECT_DISABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_JAVA_STORE_DIRECT_DISABLED:()=>lB" | R3 |
| `CCR_AGENT_PROXY_LONG_POOL_IDLE_DISABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_LONG_POOL_IDLE_DISABLED:()=>NB" | R3 |
| `CCR_AGENT_PROXY_MAX_BUSY_TUNNELS` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_MAX_BUSY_TUNNELS:()=>iB" | R3 |
| `CCR_AGENT_PROXY_NO_PROXY_LOCAL_ONLY` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_NO_PROXY_LOCAL_ONLY:()=>uB" | R3 |
| `CCR_AGENT_PROXY_NSS_PRIVATE_VIEW_DISABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_NSS_PRIVATE_VIEW_DISABLED:()=>mB" | R3 |
| `CCR_AGENT_PROXY_NSS_RECORDS_DISABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_NSS_RECORDS_DISABLED:()=>GB" | R3 |
| `CCR_AGENT_PROXY_RECEIVE_GATE_DISABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_RECEIVE_GATE_DISABLED:()=>UB" | R3 |
| `CCR_AGENT_PROXY_RELAY_MODE` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_RELAY_MODE:()=>SB" | R3 |
| `CCR_AGENT_PROXY_TOKEN_FILE_DESCRIPTOR` | env-var | chunk-d2gn5p84.js: "process.env.CCR_AGENT_PROXY_TOKEN_FILE_DESCRIPTOR!==void 0" | R3 |
| `CCR_AGENT_PROXY_UPLOAD_GATE_DISABLED` | env-var | chunk-gw03y702.js: "CCR_AGENT_PROXY_UPLOAD_GATE_DISABLED:()=>IB" | R3 |
| `CCR_BYOC_RESOURCE_WATCHDOG_TELEMETRY` | env-var | chunk-gw03y702.js: "CCR_BYOC_RESOURCE_WATCHDOG_TELEMETRY:()=>Ol" | R38 |
| `CCR_CHECKPOINT_URL` | env-var | chunk-gw03y702.js: "CCR_CHECKPOINT_URL:()=>Ni" | R3 |
| `CCR_ENABLE_BUNDLE` | env-var | chunk-gw03y702.js: "CCR_ENABLE_BUNDLE:()=>dB" | R3 |
| `CCR_FORCE_BUNDLE` | env-var | chunk-gw03y702.js: "CCR_FORCE_BUNDLE:()=>fB" | R3 |
| `CCR_ON_BRANCH_DEFAULT_GUARD` | env-var | chunk-gw03y702.js: "CCR_ON_BRANCH_DEFAULT_GUARD:()=>KB" | R3 |
| `CCR_SESSION_PROFILE` | env-var | chunk-gw03y702.js: "CCR_SESSION_PROFILE:()=>xi" | R3 |
| `CCR_SHR_SSE_HINTS` | env-var | chunk-c5fsrrt5.js: "process.env.CCR_SHR_SSE_HINTS),we=new of,Ze=new AbortControl" | R3 |
| `CCR_SPAWN_TIMESTAMP_MS` | env-var | chunk-m0qab6mx.js: "process.env.CCR_SPAWN_TIMESTAMP_MS,process.env.CLAUDE_CODE_S" | R3 |
| `CCR_TRIGGER_SOURCE` | env-var | chunk-gw03y702.js: "CCR_TRIGGER_SOURCE:()=>Nc" | R3 |
| `CF_PAGES` | env-var | chunk-gw03y702.js: "CF_PAGES:()=>VS" | R38 |
| `CLAUBBIT` | env-var | chunk-gw03y702.js: "CLAUBBIT:()=>li" | R38 |
| `CLAUDE_ARTIFACT_HOST_GRANT` | env-var | chunk-gw03y702.js: "CLAUDE_ARTIFACT_HOST_GRANT:()=>Bc" | R16 |
| `CLAUDE_BRIDGE_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_BASE_URL:()=>oR" | R1 |
| `CLAUDE_BRIDGE_OAUTH_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_OAUTH_TOKEN:()=>_R" | R1 |
| `CLAUDE_BRIDGE_REATTACH_GROUPING` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_REATTACH_GROUPING:()=>tR" | R1 |
| `CLAUDE_BRIDGE_REATTACH_NO_BACKFILL` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_REATTACH_NO_BACKFILL:()=>Hi" | R1 |
| `CLAUDE_BRIDGE_REATTACH_OUTBOUND_ONLY` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_REATTACH_OUTBOUND_ONLY:()=>Gi" | R1 |
| `CLAUDE_BRIDGE_REATTACH_OWNER_ACCT` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_REATTACH_OWNER_ACCT:()=>ER" | R1 |
| `CLAUDE_BRIDGE_REATTACH_OWNER_ORG` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_REATTACH_OWNER_ORG:()=>rR" | R1 |
| `CLAUDE_BRIDGE_REATTACH_SEQ` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_REATTACH_SEQ:()=>bN" | R1 |
| `CLAUDE_BRIDGE_REATTACH_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_REATTACH_SESSION:()=>eR" | R1 |
| `CLAUDE_BRIDGE_SESSION_INGRESS_URL` | env-var | chunk-gw03y702.js: "CLAUDE_BRIDGE_SESSION_INGRESS_URL:()=>sR" | R1 |
| `CLAUDE_CHROME_CLASSIFIER_FLOOR` | env-var | chunk-gw03y702.js: "CLAUDE_CHROME_CLASSIFIER_FLOOR:()=>BE" | R24 |
| `CLAUDE_CHROME_PAIRED_DEVICE_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CHROME_PAIRED_DEVICE_ID:()=>nR" | R24 |
| `CLAUDE_CHROME_PERMISSION_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CHROME_PERMISSION_MODE:()=>CR" | R24 |
| `CLAUDE_CHROME_TAB_GROUP_KEY` | env-var | chunk-gw03y702.js: "CLAUDE_CHROME_TAB_GROUP_KEY:()=>DR" | R24 |
| `CLAUDE_CODE_ACTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ACTION:()=>AR" | R38 |
| `CLAUDE_CODE_AGENT_PROXY_GH_SHIM` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AGENT_PROXY_GH_SHIM:()=>LB" | R2 |
| `CLAUDE_CODE_AGENT_PROXY_GIT_CONFIG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AGENT_PROXY_GIT_CONFIG:()=>AB" | R2 |
| `CLAUDE_CODE_AGENT_PROXY_GIT_HOSTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AGENT_PROXY_GIT_HOSTS:()=>TB" | R2 |
| `CLAUDE_CODE_AMBER_ASTROLABE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AMBER_ASTROLABE:()=>Vs" | R42 |
| `CLAUDE_CODE_ARTIFACT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT:()=>pR" | R16 |
| `CLAUDE_CODE_ARTIFACT_ASK_FIRST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_ASK_FIRST:()=>AC" | R16 |
| `CLAUDE_CODE_ARTIFACT_ASSET_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_ASSET_BASE_URL:()=>xR" | R16 |
| `CLAUDE_CODE_ARTIFACT_ASSETS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_ASSETS:()=>$n" | R16 |
| `CLAUDE_CODE_ARTIFACT_AUTO_OPEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_AUTO_OPEN:()=>UR" | R16 |
| `CLAUDE_CODE_ARTIFACT_COMMENT_FAST_ACK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_COMMENT_FAST_ACK:()=>Yn" | R16 |
| `CLAUDE_CODE_ARTIFACT_COMMENT_FAST_ACK_FIXED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_COMMENT_FAST_ACK_FIXED:()=>gn" | R16 |
| `CLAUDE_CODE_ARTIFACT_COMMENT_RESPONDER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_COMMENT_RESPONDER:()=>Wn" | R16 |
| `CLAUDE_CODE_ARTIFACT_COMMENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_COMMENTS:()=>fn" | R16 |
| `CLAUDE_CODE_ARTIFACT_COMMENTS_AUTOREACT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_COMMENTS_AUTOREACT:()=>Kn" | R16 |
| `CLAUDE_CODE_ARTIFACT_DB` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_DB:()=>yn" | R16 |
| `CLAUDE_CODE_ARTIFACT_DB_STR_REPLACE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_DB_STR_REPLACE:()=>vn" | R16 |
| `CLAUDE_CODE_ARTIFACT_DELETE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_DELETE:()=>wn" | R16 |
| `CLAUDE_CODE_ARTIFACT_FRESH_READ` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_FRESH_READ:()=>nC" | R16 |
| `CLAUDE_CODE_ARTIFACT_HOT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_HOT:()=>oC" | R16 |
| `CLAUDE_CODE_ARTIFACT_LIVE_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_LIVE_BASE_URL:()=>NR" | R16 |
| `CLAUDE_CODE_ARTIFACT_LIVE_WATCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_LIVE_WATCH:()=>zn" | R16 |
| `CLAUDE_CODE_ARTIFACT_MULTI_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_MULTI_FILE:()=>qn" | R16 |
| `CLAUDE_CODE_ARTIFACT_OPEN_ACTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_OPEN_ACTION:()=>hn" | R16 |
| `CLAUDE_CODE_ARTIFACT_OPENING_PREFETCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_OPENING_PREFETCH:()=>CC" | R16 |
| `CLAUDE_CODE_ARTIFACT_PATH_PIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_PATH_PIN:()=>_C" | R16 |
| `CLAUDE_CODE_ARTIFACT_PIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_PIN:()=>Xn" | R16 |
| `CLAUDE_CODE_ARTIFACT_PRESENCE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_PRESENCE:()=>Qn" | R16 |
| `CLAUDE_CODE_ARTIFACT_PUBLISH_EDITS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_PUBLISH_EDITS:()=>tC" | R16 |
| `CLAUDE_CODE_ARTIFACT_QUICKSTART` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_QUICKSTART:()=>sC" | R16 |
| `CLAUDE_CODE_ARTIFACT_REPL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_REPL:()=>Vn" | R16 |
| `CLAUDE_CODE_ARTIFACT_SHARE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_SHARE:()=>kn" | R16 |
| `CLAUDE_CODE_ARTIFACT_SHARE_PROBE_REUSE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_SHARE_PROBE_REUSE_MS:()=>jn" | R16 |
| `CLAUDE_CODE_ARTIFACT_START_KIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_START_KIT:()=>OC" | R16 |
| `CLAUDE_CODE_ARTIFACT_SYNC_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_SYNC_BASE_URL:()=>lR" | R16 |
| `CLAUDE_CODE_ARTIFACT_TOOLSET` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_TOOLSET:()=>EC" | R16 |
| `CLAUDE_CODE_ARTIFACT_TYPE_CATALOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_TYPE_CATALOG:()=>eC" | R16 |
| `CLAUDE_CODE_ARTIFACT_TYPE_CLOUD_CREATE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_TYPE_CLOUD_CREATE:()=>LC" | R16 |
| `CLAUDE_CODE_ARTIFACT_TYPES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_TYPES:()=>rC" | R16 |
| `CLAUDE_CODE_ARTIFACT_VERIFY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_VERIFY:()=>TC" | R16 |
| `CLAUDE_CODE_ARTIFACT_VERSIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_VERSIONS:()=>Jn" | R16 |
| `CLAUDE_CODE_ARTIFACT_VIEWER_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACT_VIEWER_BASE_URL:()=>PR" | R16 |
| `CLAUDE_CODE_ARTIFACTS_API_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACTS_API_BASE_URL:()=>IR" | R16 |
| `CLAUDE_CODE_ARTIFACTS_API_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ARTIFACTS_API_TOKEN:()=>iR" | R16 |
| `CLAUDE_CODE_ATTRIBUTION_HEADER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ATTRIBUTION_HEADER:()=>pM" | R43 |
| `CLAUDE_CODE_ATTRIBUTION_PROJECT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ATTRIBUTION_PROJECT:()=>aR" | R43 |
| `CLAUDE_CODE_BASALT_COVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BASALT_COVE:()=>YE" | R42 |
| `CLAUDE_CODE_BISON_CAIRN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BISON_CAIRN:()=>ws" | R42 |
| `CLAUDE_CODE_BREEZY_HORIZON` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BREEZY_HORIZON:()=>gE" | R42 |
| `CLAUDE_CODE_BRIDGE_CHILD_ARTIFACT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_CHILD_ARTIFACT:()=>Ap" | R1 |
| `CLAUDE_CODE_BRIDGE_CHILD_AUTO_DEFAULT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_CHILD_AUTO_DEFAULT:()=>Dp" | R1 |
| `CLAUDE_CODE_BRIDGE_CHILD_CLI_ENTRYPOINT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_CHILD_CLI_ENTRYPOINT:()=>cp" | R1 |
| `CLAUDE_CODE_BRIDGE_CHILD_HELD_TO_AUTO` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_CHILD_HELD_TO_AUTO:()=>Op" | R1 |
| `CLAUDE_CODE_BRIDGE_CHILD_MACHINE_SETTINGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_CHILD_MACHINE_SETTINGS:()=>Lp" | R1 |
| `CLAUDE_CODE_BRIDGE_CHILD_PROJECTS_ENTRYPOINT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_CHILD_PROJECTS_ENTRYPOINT:()=>Tp" | R1 |
| `CLAUDE_CODE_BRIDGE_CHILD_START_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_CHILD_START_DIR:()=>Sp" | R1 |
| `CLAUDE_CODE_BRIDGE_MCP_CARRIER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_MCP_CARRIER:()=>FR" | R1 |
| `CLAUDE_CODE_BRIDGE_OWNER_ACCOUNT_UUID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_OWNER_ACCOUNT_UUID:()=>dR" | R1 |
| `CLAUDE_CODE_BRIDGE_OWNER_ORG_UUID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_OWNER_ORG_UUID:()=>fR" | R1 |
| `CLAUDE_CODE_BRIDGE_PROMPT_SHA256` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_PROMPT_SHA256:()=>WR" | R1 |
| `CLAUDE_CODE_BRIDGE_SESSION_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_SESSION_ID:()=>gR" | R1 |
| `CLAUDE_CODE_BRIDGE_SETTINGS_BINDING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_SETTINGS_BINDING:()=>YR" | R1 |
| `CLAUDE_CODE_BRIDGE_SOURCE_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIDGE_SOURCE_DIR:()=>KR" | R1 |
| `CLAUDE_CODE_BRIEF_UPLOAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIEF_UPLOAD:()=>Ki" | R2 |
| `CLAUDE_CODE_BYOC_ENABLE_DATADOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BYOC_ENABLE_DATADOG:()=>Z_" | R38 |
| `CLAUDE_CODE_CALM_MOCHI` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CALM_MOCHI:()=>Sn" | R42 |
| `CLAUDE_CODE_CCR_AFFINITY_KEY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_AFFINITY_KEY:()=>bU" | R3 |
| `CLAUDE_CODE_CCR_EARLY_HYDRATE_PREFETCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_EARLY_HYDRATE_PREFETCH:()=>IC" | R3 |
| `CLAUDE_CODE_CCR_EARLY_PLUGINS_SYNC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_EARLY_PLUGINS_SYNC:()=>BC" | R3 |
| `CLAUDE_CODE_CCR_EARLY_REMOTE_CONNECT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_EARLY_REMOTE_CONNECT:()=>iC" | R3 |
| `CLAUDE_CODE_CCR_EARLY_SKILLS_SYNC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_EARLY_SKILLS_SYNC:()=>uC" | R3 |
| `CLAUDE_CODE_CCR_EARLY_SYNC_AFTER_SETTINGS_REFUSAL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_EARLY_SYNC_AFTER_SETTINGS_REFUSAL:()=>bC" | R3 |
| `CLAUDE_CODE_CCR_EVENT_FLUSH_POLICY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_EVENT_FLUSH_POLICY:()=>Vx" | R3 |
| `CLAUDE_CODE_CCR_LONG_POLL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_LONG_POLL:()=>NC" | R3 |
| `CLAUDE_CODE_CCR_ONE_PLUGIN_LOAD_PER_RELOAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_ONE_PLUGIN_LOAD_PER_RELOAD:()=>HC" | R3 |
| `CLAUDE_CODE_CCR_OWN_CONNECTION_POOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_OWN_CONNECTION_POOL:()=>xC" | R3 |
| `CLAUDE_CODE_CCR_SKIP_FRESH_MIGRATIONS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_SKIP_FRESH_MIGRATIONS:()=>mC" | R3 |
| `CLAUDE_CODE_CCR_SURFACE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CCR_SURFACE:()=>wx" | R3 |
| `CLAUDE_CODE_CHROME_LATE_MCP_SERVER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CHROME_LATE_MCP_SERVER:()=>jl" | R24 |
| `CLAUDE_CODE_CHROME_MCP_ORG_DENIED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CHROME_MCP_ORG_DENIED:()=>VC" | R24 |
| `CLAUDE_CODE_CHROME_SIDE_PANEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CHROME_SIDE_PANEL:()=>jU" | R24 |
| `CLAUDE_CODE_COUNT_GARBAGE_COLLECTIONS` | env-var | chunk-vs26ynve.js: ".CLAUDE_CODE_REMOTE!=="true"process.env.CLAUDE_CODE_COUNT_GARBAGE_COLLECTIONS!=="1")return;let{GCProfiler:s}=Y" | R38 |
| `CLAUDE_CODE_COWORK_FRAME_ARTIFACTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COWORK_FRAME_ARTIFACTS:()=>Ar" | R16 |
| `CLAUDE_CODE_COZY_TEAPOT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_COZY_TEAPOT:()=>KE" | R42 |
| `CLAUDE_CODE_CRYPTIC_HORIZON` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CRYPTIC_HORIZON:()=>rr" | R42 |
| `CLAUDE_CODE_CURRIED_TRINKET` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CURRIED_TRINKET:()=>WE" | R42 |
| `CLAUDE_CODE_DAPPER_CUPCAKE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DAPPER_CUPCAKE:()=>er" | R42 |
| `CLAUDE_CODE_DATADOG_FLUSH_INTERVAL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DATADOG_FLUSH_INTERVAL_MS:()=>k_" | R38 |
| `CLAUDE_CODE_DD_ERROR_TRACKING_FLUSH_INTERVAL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DD_ERROR_TRACKING_FLUSH_INTERVAL_MS:()=>j_" | R38 |
| `CLAUDE_CODE_DEEP_TWILIGHT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DEEP_TWILIGHT:()=>tr" | R42 |
| `CLAUDE_CODE_DESIGN_OAUTH_CLIENT_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DESIGN_OAUTH_CLIENT_ID:()=>bo" | R41 |
| `CLAUDE_CODE_DIAGNOSTICS_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DIAGNOSTICS_FILE:()=>u_" | R2 |
| `CLAUDE_CODE_DISABLE_ARTIFACT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ARTIFACT:()=>Vr" | R16 |
| `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC:()=>ve" | R38 |
| `CLAUDE_CODE_DISABLE_OTEL_EVENT_SKIP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_OTEL_EVENT_SKIP:()=>ke" | R32 |
| `CLAUDE_CODE_DISABLE_TURN_HANDOFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_TURN_HANDOFF:()=>qR" | R2 |
| `CLAUDE_CODE_DISABLE_ULTRAREVIEW_TRUST_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ULTRAREVIEW_TRUST_CHECK:()=>ps" | R13 |
| `CLAUDE_CODE_DISABLE_VITALS_EMITTER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_VITALS_EMITTER:()=>_p" | R38 |
| `CLAUDE_CODE_DISABLE_WORKING_SYNC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_WORKING_SYNC:()=>tp" | R2 |
| `CLAUDE_CODE_DISABLE_WORKING_SYNC_WATCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_WORKING_SYNC_WATCH:()=>Ep" | R2 |
| `CLAUDE_CODE_ELEGANT_MEADOW` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ELEGANT_MEADOW:()=>sr" | R42 |
| `CLAUDE_CODE_ELEGANT_MIST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ELEGANT_MIST:()=>$E" | R42 |
| `CLAUDE_CODE_ENABLE_DESIGN_SYNC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_DESIGN_SYNC:()=>Fs" | R41 |
| `CLAUDE_CODE_ENABLE_FEEDBACK_SURVEY_FOR_OTEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_FEEDBACK_SURVEY_FOR_OTEL:()=>fs" | R32 |
| `CLAUDE_CODE_ENABLE_SHARE_BUNDLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_SHARE_BUNDLE:()=>qs" | R16 |
| `CLAUDE_CODE_ENABLE_TELEMETRY` | env-var | chunk-6jpmprpd.js: "process.env.CLAUDE_CODE_ENABLE_TELEMETRY)" | R32 |
| `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENHANCED_TELEMETRY_BETA:()=>V_" | R32 |
| `CLAUDE_CODE_ENVIRONMENT_KIND` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENVIRONMENT_KIND:()=>np" | R3 |
| `CLAUDE_CODE_ENVIRONMENT_RUNNER_VERSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENVIRONMENT_RUNNER_VERSION:()=>Ip" | R3 |
| `CLAUDE_CODE_FEATURE_FLAGS_KICK_FROM_INIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FEATURE_FLAGS_KICK_FROM_INIT:()=>lC" | R42 |
| `CLAUDE_CODE_FEATURE_FLAGS_KICK_ON_WARM_CACHE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FEATURE_FLAGS_KICK_ON_WARM_CACHE:()=>PC" | R42 |
| `CLAUDE_CODE_FEATURE_FLAGS_REFRESH_INTERVAL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FEATURE_FLAGS_REFRESH_INTERVAL_MS:()=>DB" | R42 |
| `CLAUDE_CODE_FIZZY_GROVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FIZZY_GROVE:()=>XE" | R42 |
| `CLAUDE_CODE_FLAG_FETCH_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FLAG_FETCH_WAIT_MS:()=>$i" | R42 |
| `CLAUDE_CODE_FLAG_SURFACE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FLAG_SURFACE:()=>kU" | R38 |
| `CLAUDE_CODE_FORCE_BRIDGE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_BRIDGE:()=>qi" | R1 |
| `CLAUDE_CODE_GATEWAY_HINT_HEADERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GATEWAY_HINT_HEADERS:()=>pO" | R15 |
| `CLAUDE_CODE_GB_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GB_BASE_URL:()=>CB" | R42 |
| `CLAUDE_CODE_GB_DISK_CACHE_WHEN_TELEMETRY_OFF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GB_DISK_CACHE_WHEN_TELEMETRY_OFF:()=>ys" | R38 |
| `CLAUDE_CODE_GENTLE_PARASOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GENTLE_PARASOL:()=>FE" | R42 |
| `CLAUDE_CODE_GORSE_PLOVER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GORSE_PLOVER:()=>Xs" | R42 |
| `CLAUDE_CODE_GROWTHBOOK_KICK_FROM_INIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GROWTHBOOK_KICK_FROM_INIT:()=>MC" | R42 |
| `CLAUDE_CODE_GROWTHBOOK_KICK_ON_WARM_CACHE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GROWTHBOOK_KICK_ON_WARM_CACHE:()=>aC" | R42 |
| `CLAUDE_CODE_GZIP_CCR_REQUEST_BODIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GZIP_CCR_REQUEST_BODIES:()=>yM" | R3 |
| `CLAUDE_CODE_GZIP_DATADOG_LOGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GZIP_DATADOG_LOGS:()=>vM" | R38 |
| `CLAUDE_CODE_HARBOR_KITE_CLOUD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HARBOR_KITE_CLOUD:()=>nn" | R3 |
| `CLAUDE_CODE_HARMONIC_RIDDLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HARMONIC_RIDDLE:()=>Tn" | R42 |
| `CLAUDE_CODE_HFI_BEARER_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HFI_BEARER_TOKEN:()=>Ro" | R15 |
| `CLAUDE_CODE_HOME_SEED_HOLD_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOME_SEED_HOLD_TIMEOUT_MS:()=>bp" | R2 |
| `CLAUDE_CODE_HOME_SEED_VERDICT_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOME_SEED_VERDICT_TIMEOUT_MS:()=>Hp" | R2 |
| `CLAUDE_CODE_HUMBLE_HAMMOCK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HUMBLE_HAMMOCK:()=>JE" | R42 |
| `CLAUDE_CODE_INDEXED_SALAMANDER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_INDEXED_SALAMANDER:()=>qE" | R42 |
| `CLAUDE_CODE_JOYFUL_DOVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_JOYFUL_DOVE:()=>xr" | R42 |
| `CLAUDE_CODE_JUNIPER_SUNDIAL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_JUNIPER_SUNDIAL:()=>Zs" | R42 |
| `CLAUDE_CODE_LANTERN_PRISM` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LANTERN_PRISM:()=>Cn" | R42 |
| `CLAUDE_CODE_LARCH_CISTERN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LARCH_CISTERN:()=>hs" | R42 |
| `CLAUDE_CODE_LEGACY_BUNDLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LEGACY_BUNDLE:()=>kR" | R2 |
| `CLAUDE_CODE_LOOKING_GLASS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LOOKING_GLASS:()=>DO" | R42 |
| `CLAUDE_CODE_NANKEEN_KESTREL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NANKEEN_KESTREL:()=>Kr" | R42 |
| `CLAUDE_CODE_OTEL_CONTENT_MAX_LENGTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OTEL_CONTENT_MAX_LENGTH:()=>Mt" | R32 |
| `CLAUDE_CODE_OTEL_DIAG_STDERR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OTEL_DIAG_STDERR:()=>J_" | R32 |
| `CLAUDE_CODE_OTEL_FLUSH_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OTEL_FLUSH_TIMEOUT_MS:()=>w_" | R32 |
| `CLAUDE_CODE_OTEL_HEADERS_HELPER_DEBOUNCE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OTEL_HEADERS_HELPER_DEBOUNCE_MS:()=>X_" | R32 |
| `CLAUDE_CODE_OTEL_SHUTDOWN_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OTEL_SHUTDOWN_TIMEOUT_MS:()=>h_" | R32 |
| `CLAUDE_CODE_PARSED_WILLOW` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PARSED_WILLOW:()=>or" | R42 |
| `CLAUDE_CODE_PEPPY_STARLIGHT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PEPPY_STARLIGHT:()=>VE" | R42 |
| `CLAUDE_CODE_PERFETTO_TRACE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PERFETTO_TRACE:()=>m_" | R38 |
| `CLAUDE_CODE_PERFETTO_WRITE_INTERVAL_S` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PERFETTO_WRITE_INTERVAL_S:()=>F_" | R38 |
| `CLAUDE_CODE_PEWTER_OWL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PEWTER_OWL:()=>UO" | R42 |
| `CLAUDE_CODE_POLISHED_DEWDROP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POLISHED_DEWDROP:()=>jE" | R42 |
| `CLAUDE_CODE_PROFILE_STARTUP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROFILE_STARTUP:()=>G_" | R38 |
| `CLAUDE_CODE_PROGRAM_USE_CASE_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROGRAM_USE_CASE_ID:()=>xp" | R38 |
| `CLAUDE_CODE_PROGRAM_USE_CASE_STAMPED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROGRAM_USE_CASE_STAMPED:()=>Np" | R38 |
| `CLAUDE_CODE_PROJECTS_FEATURE_FLAGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROJECTS_FEATURE_FLAGS:()=>nO" | R42 |
| `CLAUDE_CODE_PROPAGATE_TRACEPARENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROPAGATE_TRACEPARENT:()=>RO" | R32 |
| `CLAUDE_CODE_QUIET_GIRAFFE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUIET_GIRAFFE:()=>CO" | R42 |
| `CLAUDE_CODE_REMOTE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE:()=>Sx" | R3 |
| `CLAUDE_CODE_REMOTE_ENVIRONMENT_TYPE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_ENVIRONMENT_TYPE:()=>lU" | R3 |
| `CLAUDE_CODE_REMOTE_HERMETIC_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_HERMETIC_MODE:()=>cx" | R3 |
| `CLAUDE_CODE_REMOTE_MCP_CONFIG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_MCP_CONFIG:()=>PU" | R3 |
| `CLAUDE_CODE_REMOTE_RAW_EVENTS_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_RAW_EVENTS_FILE:()=>aU" | R3 |
| `CLAUDE_CODE_REMOTE_SDK_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_SDK_URL:()=>BU" | R3 |
| `CLAUDE_CODE_REMOTE_SEND_KEEPALIVES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_SEND_KEEPALIVES:()=>Rx" | R3 |
| `CLAUDE_CODE_REMOTE_SESSION_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_SESSION_ID:()=>uU" | R3 |
| `CLAUDE_CODE_REMOTE_SESSION_ORIGIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_SESSION_ORIGIN:()=>HU" | R3 |
| `CLAUDE_CODE_REMOTE_STALL_CHECK_INTERVAL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_STALL_CHECK_INTERVAL_MS:()=>px" | R3 |
| `CLAUDE_CODE_REMOTE_TOOLS_DESKTOP_APP_HOST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_TOOLS_DESKTOP_APP_HOST:()=>uA" | R8 |
| `CLAUDE_CODE_REMOTE_TOOLS_FORWARD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_TOOLS_FORWARD:()=>aA" | R8 |
| `CLAUDE_CODE_REMOTE_TOOLS_HOST_ALLOWS_UNATTENDED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_TOOLS_HOST_ALLOWS_UNATTENDED:()=>Gr" | R8 |
| `CLAUDE_CODE_REMOTE_TOOLS_HOST_IDLE_RELEASE_MINUTES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_TOOLS_HOST_IDLE_RELEASE_MINUTES:()=>mr" | R8 |
| `CLAUDE_CODE_REMOTE_TOOLS_MCP_ONLY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_TOOLS_MCP_ONLY:()=>Fr" | R8 |
| `CLAUDE_CODE_REMOTE_TOOLS_PIN_STORED_LOGIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REMOTE_TOOLS_PIN_STORED_LOGIN:()=>ur" | R8 |
| `CLAUDE_CODE_REPORT_REPO_PROVENANCE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REPORT_REPO_PROVENANCE:()=>Ix" | R3 |
| `CLAUDE_CODE_RIPPLING_TULIP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RIPPLING_TULIP:()=>Ln" | R42 |
| `CLAUDE_CODE_RUNNER_MODEL_SOCKET` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RUNNER_MODEL_SOCKET:()=>ao" | R7 |
| `CLAUDE_CODE_RUNNER_START_NOTES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RUNNER_START_NOTES:()=>xl" | R7 |
| `CLAUDE_CODE_RUSTLING_PIXEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RUSTLING_PIXEL:()=>ZE" | R42 |
| `CLAUDE_CODE_SDK_HAS_SESSIONS_OAUTH_REFRESH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SDK_HAS_SESSIONS_OAUTH_REFRESH:()=>fo" | R2 |
| `CLAUDE_CODE_SEND_FEEDBACK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SEND_FEEDBACK:()=>is" | R29 |
| `CLAUDE_CODE_SESSION_ACCESS_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_ACCESS_TOKEN:()=>ho" | R3 |
| `CLAUDE_CODE_SESSION_CREATED_AT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_CREATED_AT_MS:()=>XU" | R38 |
| `CLAUDE_CODE_SESSION_ORIGIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_ORIGIN:()=>hU" | R38 |
| `CLAUDE_CODE_SESSIONS_OAUTH_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSIONS_OAUTH_TOKEN:()=>Ko" | R2 |
| `CLAUDE_CODE_SHINY_FOUNTAIN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SHINY_FOUNTAIN:()=>_r" | R42 |
| `CLAUDE_CODE_SKIP_HFI_VERSION_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_HFI_VERSION_CHECK:()=>YB" | R15 |
| `CLAUDE_CODE_SKIP_REPO_UPLOAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_REPO_UPLOAD:()=>KD" | R3 |
| `CLAUDE_CODE_SLOW_OPERATION_THRESHOLD_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SLOW_OPERATION_THRESHOLD_MS:()=>Da" | R38 |
| `CLAUDE_CODE_SNAPPY_PELICAN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SNAPPY_PELICAN:()=>yE" | R42 |
| `CLAUDE_CODE_SORTED_OTTER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SORTED_OTTER:()=>hE" | R42 |
| `CLAUDE_CODE_SPEND_PROJECT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SPEND_PROJECT:()=>oI" | R38 |
| `CLAUDE_CODE_SPEND_TAGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SPEND_TAGS:()=>_I" | R38 |
| `CLAUDE_CODE_STELLAR_DRIFT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STELLAR_DRIFT:()=>QE" | R42 |
| `CLAUDE_CODE_TAGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TAGS:()=>eI" | R38 |
| `CLAUDE_CODE_TELEPORT_MOVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TELEPORT_MOVE:()=>SN" | R4 |
| `CLAUDE_CODE_THINKING_RESUMPTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_THINKING_RESUMPTION:()=>kE" | R2 |
| `CLAUDE_CODE_THISTLE_GREBE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_THISTLE_GREBE:()=>HE" | R42 |
| `CLAUDE_CODE_THREAD_CPU_ONE_IN` | env-var | chunk-k5w7x71a.js: "f_hosted")return;let s=Number(process.env.CLAUDE_CODE_THREAD_CPU_ONE_IN);if(!Number.isSafeInteger(s)s<1e*s>" | R38 |
| `CLAUDE_CODE_THRIFTY_SONIC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_THRIFTY_SONIC:()=>dE" | R42 |
| `CLAUDE_CODE_TOASTY_THIMBLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOASTY_THIMBLE:()=>mE" | R42 |
| `CLAUDE_CODE_TRIGGER_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TRIGGER_ID:()=>LI" | R38 |
| `CLAUDE_CODE_ULTRAREVIEW_LAUNCH_RECORD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ULTRAREVIEW_LAUNCH_RECORD:()=>SI" | R13 |
| `CLAUDE_CODE_ULTRAREVIEW_PR_AS_MERGED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ULTRAREVIEW_PR_AS_MERGED:()=>cI" | R13 |
| `CLAUDE_CODE_ULTRAREVIEW_REVIEW_MD_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ULTRAREVIEW_REVIEW_MD_FILE:()=>RI" | R13 |
| `CLAUDE_CODE_VOICE_FORWARD_INTERIMS_TYPED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_VOICE_FORWARD_INTERIMS_TYPED:()=>UN" | R27 |
| `CLAUDE_CODE_WARN_DISK_FREE_GIB` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WARN_DISK_FREE_GIB:()=>Cl" | R7 |
| `CLAUDE_CODE_WARN_MEMORY_FREE_GIB` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WARN_MEMORY_FREE_GIB:()=>Dl" | R7 |
| `CLAUDE_CODE_WHIMSICAL_ELEPHANT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WHIMSICAL_ELEPHANT:()=>Er" | R42 |
| `CLAUDE_CODE_WILLOW_TERN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WILLOW_TERN:()=>js" | R42 |
| `CLAUDE_CODE_WISE_COMET` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WISE_COMET:()=>zE" | R42 |
| `CLAUDE_CODE_WITHHOLD_PRODUCT_EVENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WITHHOLD_PRODUCT_EVENTS:()=>MI" | R38 |
| `CLAUDE_CODE_WITTY_DEWDROP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WITTY_DEWDROP:()=>GE" | R42 |
| `CLAUDE_CODE_WOBBLY_TOUCAN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WOBBLY_TOUCAN:()=>wE" | R42 |
| `CLAUDE_CODE_WORKER_CHECKIN_SCHEDULE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKER_CHECKIN_SCHEDULE:()=>aI" | R3 |
| `CLAUDE_CODE_WORKER_EPOCH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKER_EPOCH:()=>Al" | R3 |
| `CLAUDE_CODE_WORKSPACE_HOST_PATHS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_WORKSPACE_HOST_PATHS:()=>BI" | R38 |
| `CLAUDE_GATEWAY_ALLOW_LOOPBACK` | env-var | chunk-gw03y702.js: "CLAUDE_GATEWAY_ALLOW_LOOPBACK:()=>oB" | R15 |
| `CLAUDE_GATEWAY_DRAIN_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_GATEWAY_DRAIN_TIMEOUT_MS:()=>eB" | R15 |
| `CLAUDE_GATEWAY_IDP_CONNECT_BY_HOSTNAME` | env-var | chunk-gw03y702.js: "CLAUDE_GATEWAY_IDP_CONNECT_BY_HOSTNAME:()=>tB" | R15 |
| `CLAUDE_GATEWAY_LOG_FORMAT` | env-var | chunk-gw03y702.js: "CLAUDE_GATEWAY_LOG_FORMAT:()=>rB" | R15 |
| `CLAUDE_GATEWAY_LOG_LEVEL` | env-var | chunk-gw03y702.js: "CLAUDE_GATEWAY_LOG_LEVEL:()=>EB" | R15 |
| `CLAUDE_GATEWAY_PROXY_IS_EGRESS_BOUNDARY` | env-var | chunk-gw03y702.js: "CLAUDE_GATEWAY_PROXY_IS_EGRESS_BOUNDARY:()=>_B" | R15 |
| `CLAUDE_INTERNAL_FC_OVERRIDES` | env-var | chunk-gw03y702.js: "CLAUDE_INTERNAL_FC_OVERRIDES:()=>fI" | R42 |
| `CLAUDE_PROJECT_UUID` | env-var | chunk-gw03y702.js: "CLAUDE_PROJECT_UUID:()=>gI" | R2 |
| `CLAUDE_REMOTE_CONTROL_SESSION_NAME_PREFIX` | env-var | chunk-gw03y702.js: "CLAUDE_REMOTE_CONTROL_SESSION_NAME_PREFIX:()=>wI" | R1 |
| `CLAUDE_REMOTE_WORKFLOW_ARGS` | env-var | chunk-gw03y702.js: "CLAUDE_REMOTE_WORKFLOW_ARGS:()=>hI" | R10 |
| `CLAUDE_REMOTE_WORKFLOW_SCRIPT` | env-var | chunk-gw03y702.js: "CLAUDE_REMOTE_WORKFLOW_SCRIPT:()=>XI" | R10 |
| `CLAUDE_RUNNER_ACTIVITY_FD` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_ACTIVITY_FD:()=>Sl" | R3 |
| `CLAUDE_RUNNER_ALIVE_EVERY_MS` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_ALIVE_EVERY_MS:()=>cl" | R3 |
| `CLAUDE_RUNNER_CLIENT_PLATFORM` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_CLIENT_PLATFORM:()=>kI" | R3 |
| `CLAUDE_RUNNER_DISABLE_AWAITING_ACTION_OVERRIDE` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_DISABLE_AWAITING_ACTION_OVERRIDE:()=>NO" | R3 |
| `CLAUDE_RUNNER_DISABLE_RENEWAL_WARNING` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_DISABLE_RENEWAL_WARNING:()=>PO" | R3 |
| `CLAUDE_RUNNER_DISABLE_START_HEARTBEATS` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_DISABLE_START_HEARTBEATS:()=>aO" | R3 |
| `CLAUDE_RUNNER_DISABLE_TURN_BEGAN_BEFORE_INIT` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_DISABLE_TURN_BEGAN_BEFORE_INIT:()=>MO" | R3 |
| `CLAUDE_RUNNER_FETCH_DEPTH` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_FETCH_DEPTH:()=>jI" | R3 |
| `CLAUDE_RUNNER_FETCH_SERVER_PROGRESS_CAP_MS` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_FETCH_SERVER_PROGRESS_CAP_MS:()=>ZI" | R3 |
| `CLAUDE_RUNNER_HOST_DISABLES_AUTO_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_HOST_DISABLES_AUTO_MODE:()=>il" | R7 |
| `CLAUDE_RUNNER_OFFERS_NEW_MACHINE` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_OFFERS_NEW_MACHINE:()=>Ul" | R3 |
| `CLAUDE_RUNNER_REPORT_READY_IDLE` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_REPORT_READY_IDLE:()=>Rl" | R3 |
| `CLAUDE_RUNNER_SESSION_UUID` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_SESSION_UUID:()=>JI" | R3 |
| `CLAUDE_RUNNER_SKIP_GIT_VERIFY` | env-var | chunk-a5h1fey1.js: "process.env.CLAUDE_RUNNER_SKIP_GIT_VERIFY!=="1")try{await ta" | R3 |
| `CLAUDE_RUNNER_START_FOLDER` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_START_FOLDER:()=>Il" | R3 |
| `CLAUDE_RUNNER_UPDATE_BIN` | env-var | chunk-gw03y702.js: "CLAUDE_RUNNER_UPDATE_BIN:()=>pl" | R3 |
| `CLAUDE_RUNNER_USE_GIT_PROXY` | env-var | chunk-c5fsrrt5.js: "process.env.CLAUDE_RUNNER_USE_GIT_PROXY),noCloneThroughAgent" | R3 |
| `CLAUDE_SERVE_DRAIN_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_SERVE_DRAIN_TIMEOUT_MS:()=>Nl" | R7 |
| `CLAUDE_SESSION_INGRESS_TOKEN_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_SESSION_INGRESS_TOKEN_FILE:()=>Mo" | R3 |
| `CLAUDE_TRUSTED_DEVICE_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_TRUSTED_DEVICE_TOKEN:()=>ko" | R2 |
| `CODER` | env-var | chunk-gw03y702.js: "CODER:()=>HS" | R38 |
| `CODER_WORKSPACE_NAME` | env-var | chunk-gw03y702.js: "CODER_WORKSPACE_NAME:()=>GS" | R38 |
| `CODESPACES` | env-var | chunk-gw03y702.js: "CODESPACES:()=>bS" | R38 |
| `CURSOR_TRACE_ID` | env-var | chunk-gw03y702.js: "CURSOR_TRACE_ID:()=>VT" | R38 |
| `DAYTONA_WS_ID` | env-var | chunk-gw03y702.js: "DAYTONA_WS_ID:()=>dS" | R38 |
| `DEMO_VERSION` | env-var | chunk-gw03y702.js: "DEMO_VERSION:()=>Uc" | R38 |
| `DENO_DEPLOYMENT_ID` | env-var | chunk-gw03y702.js: "DENO_DEPLOYMENT_ID:()=>wS" | R38 |
| `DEVPOD` | env-var | chunk-gw03y702.js: "PACE_NAME)return"coder";if(Ie(process.env.DEVPOD)process.env.DEVPOD_WORKSPACE_UID)retu" | R38 |
| `DEVPOD_WORKSPACE_UID` | env-var | chunk-gw03y702.js: "r";if(Ie(process.env.DEVPOD)process.env.DEVPOD_WORKSPACE_UID)return"devpod";if(process.env.DAYTONA_W" | R38 |
| `DISABLE_BUG_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_BUG_COMMAND:()=>fO" | R28 |
| `DISABLE_ERROR_REPORTING` | env-var | chunk-gw03y702.js: "DISABLE_ERROR_REPORTING:()=>YO" | R38 |
| `DISABLE_FEEDBACK_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_FEEDBACK_COMMAND:()=>yO" | R28 |
| `DISABLE_GROWTHBOOK` | env-var | chunk-gw03y702.js: "DISABLE_GROWTHBOOK:()=>vO" | R42 |
| `DISABLE_INSTALL_GITHUB_APP_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_INSTALL_GITHUB_APP_COMMAND:()=>VO" | R35 |
| `DISABLE_TELEMETRY` | env-var | chunk-gw03y702.js: "DISABLE_TELEMETRY:()=>$O" | R38 |
| `DO_NOT_TRACK` | env-var | chunk-gw03y702.js: "DO_NOT_TRACK:()=>sT" | R38 |
| `DYNO` | env-var | chunk-gw03y702.js: "DYNO:()=>vS" | R38 |
| `ENABLE_BETA_TRACING_DETAILED` | env-var | chunk-gw03y702.js: "ENABLE_BETA_TRACING_DETAILED:()=>_A" | R38 |
| `ENABLE_ENHANCED_TELEMETRY_BETA` | env-var | chunk-gw03y702.js: "ENABLE_ENHANCED_TELEMETRY_BETA:()=>EA" | R32 |
| `ENVIRONMENT_SERVICE_KEY` | env-var | chunk-gw03y702.js: "ENVIRONMENT_SERVICE_KEY:()=>Uo" | R7 |
| `FLY_APP_NAME` | env-var | chunk-gw03y702.js: "ss.env.DYNO)return"heroku";if(process.env.FLY_APP_NAMEprocess.env.FLY_MACHINE_ID)return"fly." | R38 |
| `FLY_MACHINE_ID` | env-var | chunk-gw03y702.js: ";if(process.env.FLY_APP_NAMEprocess.env.FLY_MACHINE_ID)return"fly.io";if(Ie(process.env.CF_PAG" | R38 |
| `GITHUB_ACTION_INPUTS` | env-var | chunk-gw03y702.js: "GITHUB_ACTION_INPUTS:()=>SS" | R35 |
| `GITHUB_ACTION_PATH` | env-var | chunk-gw03y702.js: "GITHUB_ACTION_PATH:()=>cS" | R35 |
| `GITHUB_ACTIONS` | env-var | chunk-gw03y702.js: "GITHUB_ACTIONS:()=>TS" | R38 |
| `GITHUB_ACTOR` | env-var | chunk-gw03y702.js: "GITHUB_ACTOR:()=>RS" | R38 |
| `GITHUB_ACTOR_ID` | env-var | chunk-gw03y702.js: "GITHUB_ACTOR_ID:()=>pS" | R38 |
| `GITHUB_ENV` | env-var | chunk-gw03y702.js: "GITHUB_ENV:()=>AS" | R35 |
| `GITHUB_EVENT_NAME` | env-var | chunk-gw03y702.js: "GITHUB_EVENT_NAME:()=>US" | R38 |
| `GITHUB_EVENT_PATH` | env-var | chunk-gw03y702.js: "GITHUB_EVENT_PATH:()=>IS" | R35 |
| `GITHUB_REPOSITORY` | env-var | chunk-gw03y702.js: "GITHUB_REPOSITORY:()=>iS" | R38 |
| `GITHUB_REPOSITORY_ID` | env-var | chunk-gw03y702.js: "GITHUB_REPOSITORY_ID:()=>xS" | R38 |
| `GITHUB_REPOSITORY_OWNER` | env-var | chunk-gw03y702.js: "GITHUB_REPOSITORY_OWNER:()=>NS" | R38 |
| `GITHUB_REPOSITORY_OWNER_ID` | env-var | chunk-gw03y702.js: "GITHUB_REPOSITORY_OWNER_ID:()=>lS" | R38 |
| `GITHUB_WORKSPACE` | env-var | chunk-gw03y702.js: "GITHUB_WORKSPACE:()=>LS" | R35 |
| `GITPOD_WORKSPACE_ID` | env-var | chunk-gw03y702.js: "GITPOD_WORKSPACE_ID:()=>mS" | R38 |
| `GOOGLE_CLOUD_WORKSTATIONS` | env-var | chunk-gw03y702.js: "GOOGLE_CLOUD_WORKSTATIONS:()=>FS" | R38 |
| `IS_DEMO` | env-var | chunk-gw03y702.js: "IS_DEMO:()=>pc" | R38 |
| `LOCAL_BRIDGE` | env-var | chunk-gw03y702.js: "LOCAL_BRIDGE:()=>iN" | R1 |
| `NETLIFY` | env-var | chunk-gw03y702.js: "NETLIFY:()=>yS" | R38 |
| `OTEL_ATTRIBUTE_VALUE_LENGTH_LIMIT` | env-var | chunk-gw03y702.js: "OTEL_ATTRIBUTE_VALUE_LENGTH_LIMIT:()=>Nt" | R32 |
| `OTEL_EXPORTER_OTLP_CERTIFICATE` | env-var | chunk-dqefgtkm.js: "any:["OTEL_EXPORTER_OTLP_CERTIFICATE","OTEL_EXPORTER_OTLP_CLIENT_CERTIFICATE","OTEL_EXPORTER_OTLP_CLIENT_KEY"]" | R32 |
| `OTEL_EXPORTER_OTLP_CLIENT_CERTIFICATE` | env-var | chunk-dqefgtkm.js: "any:["OTEL_EXPORTER_OTLP_CERTIFICATE","OTEL_EXPORTER_OTLP_CLIENT_CERTIFICATE","OTEL_EXPORTER_OTLP_CLIENT_KEY"]" | R32 |
| `OTEL_EXPORTER_OTLP_CLIENT_KEY` | env-var | chunk-dqefgtkm.js: "any:["OTEL_EXPORTER_OTLP_CERTIFICATE","OTEL_EXPORTER_OTLP_CLIENT_CERTIFICATE","OTEL_EXPORTER_OTLP_CLIENT_KEY"]" | R32 |
| `OTEL_EXPORTER_OTLP_COMPRESSION` | env-var | chunk-x2qa0apw.js: "OTEL_EXPORTER_OTLP_COMPRESSION" | R32 |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_ENDPOINT:()=>q_" | R32 |
| `OTEL_EXPORTER_OTLP_HEADERS` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_HEADERS:()=>ot" | R32 |
| `OTEL_EXPORTER_OTLP_INSECURE` | env-var | chunk-syhs84qr.js: "OTEL_EXPORTER_OTLP_INSECURE" | R32 |
| `OTEL_EXPORTER_OTLP_LOGS_ENDPOINT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT:()=>nt" | R32 |
| `OTEL_EXPORTER_OTLP_LOGS_HEADERS` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_LOGS_HEADERS:()=>Ct" | R32 |
| `OTEL_EXPORTER_OTLP_LOGS_PROTOCOL` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_LOGS_PROTOCOL:()=>Dt" | R32 |
| `OTEL_EXPORTER_OTLP_LOGS_TIMEOUT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_LOGS_TIMEOUT:()=>Et" | R32 |
| `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT:()=>Ot" | R32 |
| `OTEL_EXPORTER_OTLP_METRICS_HEADERS` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_METRICS_HEADERS:()=>At" | R32 |
| `OTEL_EXPORTER_OTLP_METRICS_PROTOCOL` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_METRICS_PROTOCOL:()=>Lt" | R32 |
| `OTEL_EXPORTER_OTLP_METRICS_TEMPORALITY_PREFERENCE` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_METRICS_TEMPORALITY_PREFERENCE:()=>Tt" | R32 |
| `OTEL_EXPORTER_OTLP_METRICS_TIMEOUT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_METRICS_TIMEOUT:()=>et" | R32 |
| `OTEL_EXPORTER_OTLP_PROTOCOL` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_PROTOCOL:()=>_t" | R32 |
| `OTEL_EXPORTER_OTLP_TIMEOUT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_TIMEOUT:()=>tt" | R32 |
| `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT:()=>St" | R32 |
| `OTEL_EXPORTER_OTLP_TRACES_HEADERS` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_TRACES_HEADERS:()=>ct" | R32 |
| `OTEL_EXPORTER_OTLP_TRACES_PROTOCOL` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_TRACES_PROTOCOL:()=>Rt" | R32 |
| `OTEL_EXPORTER_OTLP_TRACES_TIMEOUT` | env-var | chunk-gw03y702.js: "OTEL_EXPORTER_OTLP_TRACES_TIMEOUT:()=>st" | R32 |
| `OTEL_EXPORTER_PROMETHEUS_HOST` | env-var | chunk-0chtp29n.js: "process.env.OTEL_EXPORTER_PROMETHEUS_HOST" | R32 |
| `OTEL_EXPORTER_PROMETHEUS_PORT` | env-var | chunk-0chtp29n.js: "OTEL_EXPORTER_PROMETHEUS_PORT" | R32 |
| `OTEL_LOG_ASSISTANT_RESPONSES` | env-var | chunk-gw03y702.js: "OTEL_LOG_ASSISTANT_RESPONSES:()=>Bt" | R32 |
| `OTEL_LOG_MANAGED_SETTINGS` | env-var | chunk-gw03y702.js: "OTEL_LOG_MANAGED_SETTINGS:()=>Ht" | R32 |
| `OTEL_LOG_RAW_API_BODIES` | env-var | chunk-gw03y702.js: "OTEL_LOG_RAW_API_BODIES:()=>Gt" | R32 |
| `OTEL_LOG_SYSTEM_PROMPTS` | env-var | changelog 2.1.346: "Added `OTEL_LOG_SYSTEM_PROMPTS`" | R32 |
| `OTEL_LOG_TOOL_CONTENT` | env-var | chunk-gw03y702.js: "OTEL_LOG_TOOL_CONTENT:()=>ut" | R32 |
| `OTEL_LOG_TOOL_DETAILS` | env-var | chunk-gw03y702.js: "OTEL_LOG_TOOL_DETAILS:()=>bt" | R32 |
| `OTEL_LOG_TOOL_NAMES` | env-var | changelog 2.1.352: "Added `OTEL_LOG_TOOL_NAMES` to log MCP, skill and plugin names, without tool inputs" | R32 |
| `OTEL_LOG_USER_PROMPTS` | env-var | chunk-gw03y702.js: "OTEL_LOG_USER_PROMPTS:()=>at" | R32 |
| `OTEL_LOGRECORD_ATTRIBUTE_VALUE_LENGTH_LIMIT` | env-var | chunk-gw03y702.js: "OTEL_LOGRECORD_ATTRIBUTE_VALUE_LENGTH_LIMIT:()=>lt" | R32 |
| `OTEL_LOGS_EXPORT_INTERVAL` | env-var | chunk-gw03y702.js: "OTEL_LOGS_EXPORT_INTERVAL:()=>Ut" | R32 |
| `OTEL_LOGS_EXPORTER` | env-var | chunk-gw03y702.js: "OTEL_LOGS_EXPORTER:()=>z_" | R32 |
| `OTEL_METRIC_EXPORT_INTERVAL` | env-var | chunk-gw03y702.js: "OTEL_METRIC_EXPORT_INTERVAL:()=>pt" | R32 |
| `OTEL_METRICS_EXPORTER` | env-var | chunk-gw03y702.js: "OTEL_METRICS_EXPORTER:()=>Q_" | R32 |
| `OTEL_METRICS_INCLUDE_ACCOUNT_UUID` | env-var | chunk-v3g1848h.js: "OTEL_METRICS_INCLUDE_SESSION_ID:!0,OTEL_METRICS_INCLUDE_VERSION:!1,OTEL_METRICS_INCLUDE_ACCOUNT_UUID:!0,OTEL_METRICS_INCLUDE_ENTRYPOINT:!1" | R32 |
| `OTEL_METRICS_INCLUDE_ENTRYPOINT` | env-var | chunk-v3g1848h.js: "OTEL_METRICS_INCLUDE_SESSION_ID:!0,OTEL_METRICS_INCLUDE_VERSION:!1,OTEL_METRICS_INCLUDE_ACCOUNT_UUID:!0,OTEL_METRICS_INCLUDE_ENTRYPOINT:!1" | R32 |
| `OTEL_METRICS_INCLUDE_REPOSITORY` | env-var | chunk-v3g1848h.js: "OTEL_METRICS_INCLUDE_REPOSITORY" | R32 |
| `OTEL_METRICS_INCLUDE_RESOURCE_ATTRIBUTES` | env-var | chunk-v3g1848h.js: "OTEL_METRICS_INCLUDE_RESOURCE_ATTRIBUTES" | R32 |
| `OTEL_METRICS_INCLUDE_SESSION_ID` | env-var | chunk-v3g1848h.js: "OTEL_METRICS_INCLUDE_SESSION_ID:!0,OTEL_METRICS_INCLUDE_VERSION:!1,OTEL_METRICS_INCLUDE_ACCOUNT_UUID:!0,OTEL_METRICS_INCLUDE_ENTRYPOINT:!1" | R32 |
| `OTEL_METRICS_INCLUDE_VERSION` | env-var | chunk-v3g1848h.js: "OTEL_METRICS_INCLUDE_SESSION_ID:!0,OTEL_METRICS_INCLUDE_VERSION:!1,OTEL_METRICS_INCLUDE_ACCOUNT_UUID:!0,OTEL_METRICS_INCLUDE_ENTRYPOINT:!1" | R32 |
| `OTEL_RESOURCE_ATTRIBUTES` | env-var | chunk-gw03y702.js: "OTEL_RESOURCE_ATTRIBUTES:()=>it" | R32 |
| `OTEL_RESOURCE_INCLUDE_HOST` | env-var | chunk-gw03y702.js: "OTEL_RESOURCE_INCLUDE_HOST:()=>xt" | R32 |
| `OTEL_SERVICE_NAME` | env-var | chunk-dqefgtkm.js: "OTEL_SERVICE_NAME" | R32 |
| `OTEL_SPAN_ATTRIBUTE_VALUE_LENGTH_LIMIT` | env-var | chunk-gw03y702.js: "OTEL_SPAN_ATTRIBUTE_VALUE_LENGTH_LIMIT:()=>Pt" | R32 |
| `OTEL_TRACES_EXPORT_INTERVAL` | env-var | chunk-gw03y702.js: "OTEL_TRACES_EXPORT_INTERVAL:()=>It" | R32 |
| `OTEL_TRACES_EXPORTER` | env-var | chunk-gw03y702.js: "OTEL_TRACES_EXPORTER:()=>$_" | R32 |
| `OTEL_TRACES_SAMPLER` | env-var | chunk-dqefgtkm.js: "$ve("OTEL_TRACES_SAMPLER")" | R32 |
| `PROJECT_DOMAIN` | env-var | chunk-gw03y702.js: "PROJECT_DOMAIN:()=>WS" | R38 |
| `RAILWAY_ENVIRONMENT_NAME` | env-var | chunk-gw03y702.js: "env.VERCEL))return"vercel";if(process.env.RAILWAY_ENVIRONMENT_NAMEprocess.env.RAILWAY_SERVICE_NAME)retur" | R38 |
| `RAILWAY_SERVICE_NAME` | env-var | chunk-gw03y702.js: "env.RAILWAY_ENVIRONMENT_NAMEprocess.env.RAILWAY_SERVICE_NAME)return"railway";if(Ie(process.env.RENDE" | R38 |
| `RENDER` | env-var | chunk-gw03y702.js: "RENDER:()=>gS" | R38 |
| `REPL_ID` | env-var | chunk-gw03y702.js: "REPL_ID:()=>fS" | R38 |
| `REPL_SLUG` | env-var | chunk-gw03y702.js: "REPL_SLUG:()=>KS" | R38 |
| `RUNNER_ENVIRONMENT` | env-var | chunk-gw03y702.js: "RUNNER_ENVIRONMENT:()=>uS" | R38 |
| `RUNNER_OS` | env-var | chunk-gw03y702.js: "RUNNER_OS:()=>BS" | R38 |
| `SELF_HOSTED_RUNNER_AGENT_PROXY_URL` | env-var | chunk-gw03y702.js: "SELF_HOSTED_RUNNER_AGENT_PROXY_URL:()=>cB" | R7 |
| `SELF_HOSTED_RUNNER_BASE_DIR` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_BASE_DIR" | R7 |
| `SELF_HOSTED_RUNNER_CHECKOUT_HOOK_TIMEOUT_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_CHECKOUT_HOOK_TIMEOUT_MS;if(e" | R7 |
| `SELF_HOSTED_RUNNER_CLIENT_LABEL` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_CLIENT_LABEL?.trim()" | R7 |
| `SELF_HOSTED_RUNNER_CONFIGURE_GIT` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_CONFIGURE_GIT),pushOutcomeOnR" | R7 |
| `SELF_HOSTED_RUNNER_CONFINE_REPO_SETTINGS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_CONFINE_REPO_SETTINGS),startD" | R7 |
| `SELF_HOSTED_RUNNER_DEBUG_DIR` | env-var | chunk-a0j6dkg5.js: "process.env.SELF_HOSTED_RUNNER_DEBUG_DIR,logLevel:"info",shu" | R7 |
| `SELF_HOSTED_RUNNER_DEBUG_TOKEN_DIR` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_DEBUG_TOKEN_DIR,lockToAccount" | R7 |
| `SELF_HOSTED_RUNNER_DEFER_SHUTDOWN_MAX_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_DEFER_SHUTDOWN_MAX_MS=String(" | R7 |
| `SELF_HOSTED_RUNNER_DIFF_FINDS_NESTED_REPOSITORY` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_DIFF_FINDS_NESTED_REPOSITORY," | R7 |
| `SELF_HOSTED_RUNNER_DRAIN_GRACE_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_DRAIN_GRACE_MS=String(w*1000)" | R7 |
| `SELF_HOSTED_RUNNER_DRAIN_MARKER_FILE` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_DRAIN_MARKER_FILE=Li(w);break" | R7 |
| `SELF_HOSTED_RUNNER_DRAIN_WAIT_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_DRAIN_WAIT_MS;return e!==void" | R7 |
| `SELF_HOSTED_RUNNER_ENVIRONMENT_SECRET` | env-var | chunk-a0j6dkg5.js: "process.env.SELF_HOSTED_RUNNER_ENVIRONMENT_SECRET;if(s)retur" | R7 |
| `SELF_HOSTED_RUNNER_EXEC_PATH` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_EXEC_PATH,logLevel:"info",log" | R7 |
| `SELF_HOSTED_RUNNER_HEALTH_PORT` | env-var | chunk-a0j6dkg5.js: "process.env.SELF_HOSTED_RUNNER_HEALTH_PORT,xe,"SELF_HOSTED_R" | R7 |
| `SELF_HOSTED_RUNNER_HOLD_IDLE_FILE` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_HOLD_IDLE_FILE=Li(w),s.envSet" | R7 |
| `SELF_HOSTED_RUNNER_HOOKS_DIR` | env-var | chunk-a0j6dkg5.js: "process.env.SELF_HOSTED_RUNNER_HOOKS_DIR?ve(process.env.SELF" | R7 |
| `SELF_HOSTED_RUNNER_HOST_CONFIG_DIR` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_HOST_CONFIG_DIR" | R7 |
| `SELF_HOSTED_RUNNER_HOST_CONFIG_SNAPSHOT` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_HOST_CONFIG_SNAPSHOT),envSetB" | R7 |
| `SELF_HOSTED_RUNNER_IDLE_SHUTDOWN_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_IDLE_SHUTDOWN_MS=String(w*60*" | R7 |
| `SELF_HOSTED_RUNNER_LOCK_TO_ACCOUNT` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_LOCK_TO_ACCOUNT,clientLabel:p" | R7 |
| `SELF_HOSTED_RUNNER_LOG_FILE` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_LOG_FILE" | R7 |
| `SELF_HOSTED_RUNNER_MAX_HOLD_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_MAX_HOLD_MS=String(A*60*1000)" | R7 |
| `SELF_HOSTED_RUNNER_MAX_LIFETIME_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_MAX_LIFETIME_MS=String(w*60*1" | R7 |
| `SELF_HOSTED_RUNNER_NESTED_MODEL_ACCESS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_NESTED_MODEL_ACCESS,Zc),neste" | R7 |
| `SELF_HOSTED_RUNNER_NESTED_MODEL_ALLOW` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_NESTED_MODEL_ALLOW;if(i.lengt" | R7 |
| `SELF_HOSTED_RUNNER_NESTED_MODEL_CALL_BUDGET` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_NESTED_MODEL_CALL_BUDGET?.tri" | R7 |
| `SELF_HOSTED_RUNNER_NO_AGENT_PROXY_SESSION_TOKENS` | env-var | chunk-gw03y702.js: "SELF_HOSTED_RUNNER_NO_AGENT_PROXY_SESSION_TOKENS:()=>RB" | R7 |
| `SELF_HOSTED_RUNNER_POOL_SECRET` | env-var | chunk-a0j6dkg5.js: "process.env.SELF_HOSTED_RUNNER_POOL_SECRET;if(o)return t("[r" | R7 |
| `SELF_HOSTED_RUNNER_POST_SESSION_HOOK_TIMEOUT_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_POST_SESSION_HOOK_TIMEOUT_MS=" | R7 |
| `SELF_HOSTED_RUNNER_PUSH_OUTCOME_ON_RELEASE` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_PUSH_OUTCOME_ON_RELEASE),trus" | R7 |
| `SELF_HOSTED_RUNNER_REMOVE_SESSION_STATE` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_REMOVE_SESSION_STATE,bu),diff" | R7 |
| `SELF_HOSTED_RUNNER_REPOSITORY_FOLDER` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_REPOSITORY_FOLDER),confineRep" | R7 |
| `SELF_HOSTED_RUNNER_RETIRE_AT` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_RETIRE_AT=String(A);break}cas" | R7 |
| `SELF_HOSTED_RUNNER_SERVER_AUTO_MODE_LISTS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_SERVER_AUTO_MODE_LISTS),hostC" | R7 |
| `SELF_HOSTED_RUNNER_SESSION_IDLE_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_SESSION_IDLE_MS=String(w*60*1" | R7 |
| `SELF_HOSTED_RUNNER_SESSION_STOP_GRACE_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_SESSION_STOP_GRACE_MS=String(" | R7 |
| `SELF_HOSTED_RUNNER_SIGKILL_TIMEOUT_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_SIGKILL_TIMEOUT_MS!==void 0)I" | R7 |
| `SELF_HOSTED_RUNNER_SKIP_AGENT_PROXY_CHECK` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_SKIP_AGENT_PROXY_CHECK)}var z" | R7 |
| `SELF_HOSTED_RUNNER_START_DIR` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_START_DIR??"").split(","))if(" | R7 |
| `SELF_HOSTED_RUNNER_STARTUP_TIMEOUT_MS` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_STARTUP_TIMEOUT_MS;return e==" | R7 |
| `SELF_HOSTED_RUNNER_TRUST_WORKSPACE` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_TRUST_WORKSPACE,Jc),removeSes" | R7 |
| `SELF_HOSTED_RUNNER_USE_ANTHROPIC_GH` | env-var | chunk-c5fsrrt5.js: "process.env.SELF_HOSTED_RUNNER_USE_ANTHROPIC_GH,"default"),c" | R7 |
| `SESSION_INGRESS_URL` | env-var | chunk-gw03y702.js: "SESSION_INGRESS_URL:()=>Oi" | R3 |
| `SPACE_CREATOR_USER_ID` | env-var | chunk-gw03y702.js: "SPACE_CREATOR_USER_ID:()=>Cc" | R38 |
| `ULTRAPLAN_PROMPT_FILE` | env-var | chunk-gw03y702.js: "ULTRAPLAN_PROMPT_FILE:()=>Ri" | R40 |
| `USER_TYPE` | env-var | chunk-r1revdv2.js: "o,features:r}=e.config,n=o?.["process.env.USER_TYPE"]==='"ant"'&&r?.includes("NO_HOOKS_MODU" | R38 |
| `VERCEL` | env-var | chunk-gw03y702.js: "VERCEL:()=>YS" | R38 |
| `VITALS_EMITTER_BIN` | env-var | chunk-gw03y702.js: "VITALS_EMITTER_BIN:()=>pi" | R38 |
| `VOICE_STREAM_BASE_URL` | env-var | chunk-gw03y702.js: "VOICE_STREAM_BASE_URL:()=>Ui" | R27 |
| `VSCODE_GIT_ASKPASS_MAIN` | env-var | chunk-gw03y702.js: "VSCODE_GIT_ASKPASS_MAIN:()=>vT" | R38 |
| `AppifactRepl` | tool | chunk-d4xh1e67.js: "searchHint:"run appifact SDK JavaScript against an artifact",enablesCodeExe" | R17 |
| `Artifact` | tool | chunk-yx0ap946.js: "searchHint:"render an HTML file to a claude.ai web page",briefStandalone:!0" | R17 |
| `ArtifactCheck` | tool | chunk-z9depvrm.js: "_=m({addon:"check",name:DU,whenToUse:" | R17 |
| `ArtifactComments` | tool | chunk-z9depvrm.js: "searchHint:"read and reply to comment threads on a published artifact; watc" | R17 |
| `ArtifactData` | tool | chunk-z9depvrm.js: "searchHint:"read and write a published artifact's shared database",inputSch" | R17 |
| `ClaudeDesign` | tool | chunk-gy5ybzep.js: "searchHint:"work with Claude Design (claude.ai/design) projects",background" | R41 |
| `DesignSync` | tool | chunk-bg76cekt.js: "searchHint:"sync local design system components to a claude.ai/design proje" | R41 |
| `FetchInboxMessage` | tool | chunk-venzgyty.js: "searchHint:"read a relayed inbox message from a linked thread",backgroundin" | R12 |
| `ListConnectors` | tool | chunk-ektfr72p.js: "searchHint:"list the user's installed MCP connectors",backgrounding:"never" | R23 |
| `memory_list` | tool | chunk-706v46py.js: "searchHint:"list the memory stores and the documents in them",shouldDefer:!" | R19 |
| `memory_read` | tool | chunk-apeq4vjx.js: "searchHint:"read a document from a memory store",shouldDefer:!1,backgroundi" | R19 |
| `memory_write` | tool | chunk-3xbbwbcr.js: "searchHint:"save a document to a memory store",shouldDefer:!1,backgrounding" | R19 |
| `OfferChromeSetup` | tool | chunk-706v46py.js: "searchHint:"offer the user Claude in Chrome setup for their own browser",sh" | R24 |
| `Projects` | tool | chunk-pd563078.js: "searchHint:"read and write the session's attached claude.ai project",backgr" | R18 |
| `propose_skills` | tool | chunk-5gpk7yzd.js: "searchHint:"propose skills from recurring procedures for the user to review" | R22 |
| `PublishPlugin` | tool | chunk-qt883htc.js: "searchHint:"publish or share a plugin or mod with the team or organization" | R21 |
| `PushNotification` | tool | chunk-wa3pvff1.js: "searchHint:"send a notification to the user via terminal and optionally mob" | R26 |
| `ReadCloudSession` | tool | chunk-706v46py.js: "searchHint:"read a cloud session's report, transcript and status",whenToUse" | R11 |
| `ReadNotifications` | tool | chunk-706v46py.js: "searchHint:"read queued external notifications (webhooks, triggers)",backgr" | R12 |
| `RemoteTrigger` | tool | chunk-x036jae9.js: "searchHint:"manage cloud scheduled tasks (agent routines); inspect their ru" | R12 |
| `SearchMcpRegistry` | tool | chunk-yy4gj6ra.js: "searchHint:"discover MCP connectors by keyword",backgrounding:"never",maxRe" | R23 |
| `self_hosted_runner_get_pool` | tool | chunk-gv6z86c7.js: "searchHint:"read self-hosted environment aggregates and queue counts",backg" | R7 |
| `self_hosted_runner_list_runners` | tool | chunk-gv6z86c7.js: "searchHint:"list registered self-hosted runners for an environment",backgro" | R7 |
| `self_hosted_runner_list_secrets` | tool | chunk-gv6z86c7.js: "searchHint:"list self-hosted environment secrets (metadata only)",backgroun" | R7 |
| `self_hosted_runner_list_sessions` | tool | chunk-gv6z86c7.js: "searchHint:"list queued/assigned sessions in a self-hosted environment",bac" | R7 |
| `self_hosted_runner_read_health` | tool | chunk-gv6z86c7.js: "searchHint:"probe local self-hosted runner /healthz endpoint",backgrounding" | R7 |
| `self_hosted_runner_read_metrics` | tool | chunk-gv6z86c7.js: "searchHint:"read self-hosted runner Prometheus gauges from /metrics",backgr" | R7 |
| `self_hosted_runner_requeue_session` | tool | chunk-gv6z86c7.js: "searchHint:"requeue a stuck self-hosted runner session onto another runner" | R7 |
| `self_hosted_runner_spawn_local` | tool | chunk-gv6z86c7.js: "searchHint:"start a local self-hosted runner process for try-it-out",enable" | R7 |
| `self_hosted_runner_tail_log` | tool | chunk-e373c4n5.js: "searchHint:"tail self-hosted runner log file with secret redaction",backgro" | R7 |
| `SendFeedback` | tool | chunk-706v46py.js: "searchHint:"draft product or model-behavior feedback report queue",async de" | R29 |
| `SendToProject` | tool | chunk-56zj0e8g.js: "searchHint:"send this session to a Claude Project (cloud)",shouldDefer:!0,b" | R18 |
| `SendToProjectContext` | tool | chunk-56zj0e8g.js: "searchHint:"read what /send-to-project gathered about this folder",shouldDe" | R18 |
| `ShareOnboardingGuide` | tool | chunk-706v46py.js: "searchHint:"upload ONBOARDING.md and get a team share link",backgrounding:" | R20 |
| `ShowOnboardingRolePicker` | tool | chunk-706v46py.js: "searchHint:"show the Cowork onboarding role picker",backgrounding:"never",m" | R20 |
| `SuggestConnectors` | tool | chunk-yc83x6z9.js: "searchHint:"resolve MCP connector payloads by directoryUuid",backgrounding:" | R23 |
| `SuggestPluginInstall` | tool | chunk-cdj79em6.js: "searchHint:"render a plugin install card",backgrounding:"never",maxResultSi" | R21 |
| `SuggestSkills` | tool | chunk-cdj79em6.js: "searchHint:"render addable claude.ai skills by keyword",backgrounding:"neve" | R21 |
| `AppifactRepl.artifact` | tool-input-key | chunk-d4xh1e67.js: "artifact:n().refine(iH,ve).refine(vFi,{error:" | R17 |
| `AppifactRepl.code` | tool-input-key | chunk-d4xh1e67.js: "code:n().refine(iH,ve).refine(vFi,{error:(e)=" | R17 |
| `AppifactRepl.skill` | tool-input-key | chunk-d4xh1e67.js: "skill:n().min(1).refine(iH,ve).refine(vFi,{er" | R17 |
| `Artifact.action` | tool-input-key | chunk-ce30gv6s.js: "artifact:{action:"read",url:e,prompt:o,...t!==void 0&&{page:t}" | R17 |
| `Artifact.page` | tool-input-key | chunk-ce30gv6s.js: "...t!==void 0&&{page:t},...r!==void 0&&{version:r}" | R17 |
| `Artifact.prompt` | tool-input-key | chunk-ce30gv6s.js: "artifact:{action:"read",url:e,prompt:o," | R17 |
| `Artifact.url` | tool-input-key | chunk-qg1mcwy3.js: "p={input:{action:"open",url:_},unread:!1,known:!0}" | R17 |
| `Artifact.version` | tool-input-key | chunk-ce30gv6s.js: "...r!==void 0&&{version:r}}}}" | R17 |
| `ArtifactCheck.action` | tool-input-key | chunk-68anj0wf.js: "function ne(e){return Le({action:B(["verify"])" | R17 |
| `ArtifactCheck.url` | tool-input-key | chunk-68anj0wf.js: "url:n().optional().describe("verify: the artifact's claude.ai URL" | R17 |
| `ArtifactComments.acknowledge_duplicate` | tool-input-key | chunk-68anj0wf.js: "acknowledge_duplicate:i.acknowledge_duplicate,on:M().optiona" | R17 |
| `ArtifactComments.action` | tool-input-key | chunk-68anj0wf.js: "action:B(["read","reply","resolve","watch"]).describe(" | R17 |
| `ArtifactComments.cursor` | tool-input-key | chunk-68anj0wf.js: "cursor:y(i.cursor,[["comments only:","read only:"]])" | R17 |
| `ArtifactComments.on` | tool-input-key | chunk-68anj0wf.js: "on:M().optional().describe("watch only: false stops watching" | R17 |
| `ArtifactComments.replies` | tool-input-key | chunk-68anj0wf.js: "replies:M().optional().describe("watch only: true re-enables" | R17 |
| `ArtifactComments.text` | tool-input-key | chunk-68anj0wf.js: "text:i.text,cursor:y(i.cursor," | R17 |
| `ArtifactComments.thread_id` | tool-input-key | chunk-68anj0wf.js: "thread_id:y(i.thread_id,[["comments: read just"" | R17 |
| `ArtifactComments.url` | tool-input-key | chunk-68anj0wf.js: "url:n().optional().describe("The artifact's claude.ai URL." | R17 |
| `ArtifactData.action` | tool-input-key | chunk-68anj0wf.js: "action:B([...Ofn,...not,...t?[QL]:[],A1,xfn]).describe(" | R17 |
| `ArtifactData.as_level` | tool-input-key | chunk-68anj0wf.js: "as_level:y(s.as_level,[["read_db and write_db only:" | R17 |
| `ArtifactData.collection` | tool-input-key | chunk-68anj0wf.js: "collection:y(s.collection,[["Required for read_db and write_" | R17 |
| `ArtifactData.data` | tool-input-key | chunk-68anj0wf.js: "data:Te(n(),ce()).optional().describe('set and update:" | R17 |
| `ArtifactData.doc_id` | tool-input-key | chunk-68anj0wf.js: "doc_id:y(s.doc_id,[["Required for db_op"" | R17 |
| `ArtifactData.field` | tool-input-key | chunk-68anj0wf.js: "field:y(s.field,[["write_db with db_op 'str_replace' only:"" | R17 |
| `ArtifactData.file_path` | tool-input-key | chunk-68anj0wf.js: "file_path:n().optional().describe("set and update: a local" | R17 |
| `ArtifactData.ids` | tool-input-key | chunk-68anj0wf.js: "ids:P(n()).min(1).max(YAn).optional().describe(" | R17 |
| `ArtifactData.out_dir` | tool-input-key | chunk-68anj0wf.js: "out_dir:i.out_dir.describe("get, list and query: when given," | R17 |
| `ArtifactData.query` | tool-input-key | chunk-68anj0wf.js: "query:y(s.query,[["Options for db_op","Options for action"]]" | R17 |
| `ArtifactData.url` | tool-input-key | chunk-68anj0wf.js: "url:n().optional().describe("The artifact's claude.ai URL." | R17 |
| `ArtifactData.writes` | tool-input-key | chunk-68anj0wf.js: "writes:y(s.writes,[["write_db with db_op 'batch' only:"" | R17 |
| `ClaudeDesign.arguments` | tool-input-key | chunk-gy5ybzep.js: "arguments:Te(n(),ce()).default({}).describe(" | R41 |
| `ClaudeDesign.operation` | tool-input-key | chunk-gy5ybzep.js: "operation:n().regex(/^[\w.-]{1,64}$/).describ" | R41 |
| `DesignSync.assets` | tool-input-key | chunk-bg76cekt.js: "assets:P(It()).max(256).optional().describe(" | R41 |
| `DesignSync.counts` | tool-input-key | chunk-bg76cekt.js: "counts:u({total:T().int().nonnegative(),bad:T" | R41 |
| `DesignSync.deletes` | tool-input-key | chunk-bg76cekt.js: "deletes:P(n().min(1).max(Wtn)).max(256).optio" | R41 |
| `DesignSync.files` | tool-input-key | chunk-bg76cekt.js: "files:P(jt()).max(256).optional().describe("w" | R41 |
| `DesignSync.localDir` | tool-input-key | chunk-bg76cekt.js: "localDir:n().min(1).optional().describe("fina" | R41 |
| `DesignSync.method` | tool-input-key | chunk-bg76cekt.js: "method:B(Ufo),projectId:n().min(1).optional()" | R41 |
| `DesignSync.name` | tool-input-key | chunk-bg76cekt.js: "name:n().min(1).max(200).optional().describe(" | R41 |
| `DesignSync.path` | tool-input-key | chunk-bg76cekt.js: "path:n().min(1).optional().describe("get_file" | R41 |
| `DesignSync.paths` | tool-input-key | chunk-bg76cekt.js: "paths:P(n().min(1).max(Wtn)).max(256).optiona" | R41 |
| `DesignSync.planId` | tool-input-key | chunk-bg76cekt.js: "planId:n().min(1).optional().describe("write_" | R41 |
| `DesignSync.projectId` | tool-input-key | chunk-bg76cekt.js: "projectId:n().min(1).optional().describe("Req" | R41 |
| `DesignSync.writes` | tool-input-key | chunk-bg76cekt.js: "writes:P(n().min(1).max(Wtn)).max(256).option" | R41 |
| `FetchInboxMessage.file_id` | tool-input-key | chunk-venzgyty.js: "file_id:n().regex(KPn,"must be the file_id fr" | R12 |
| `ListConnectors.keywords` | tool-input-key | chunk-ektfr72p.js: "keywords:P(n().min(1).max(64)).max(8).optiona" | R23 |
| `memory_list.cursor` | tool-input-key | chunk-706v46py.js: "cursor:n().optional().describe("Path of the l" | R19 |
| `memory_list.path_prefix` | tool-input-key | chunk-706v46py.js: "path_prefix:n().optional().describe("Optional" | R19 |
| `memory_list.store` | tool-input-key | chunk-706v46py.js: "store:n().optional().describe("Id of the memo" | R19 |
| `memory_read.path` | tool-input-key | chunk-apeq4vjx.js: "path:n().describe("Path of the memory documen" | R19 |
| `memory_read.store` | tool-input-key | chunk-apeq4vjx.js: "store:n().describe(" | R19 |
| `memory_write.content` | tool-input-key | chunk-3xbbwbcr.js: "content:n().describe("Full text content to wr" | R19 |
| `memory_write.if_version` | tool-input-key | chunk-3xbbwbcr.js: "if_version:n().max(64).describe(" | R19 |
| `memory_write.path` | tool-input-key | chunk-3xbbwbcr.js: "path:n().describe("Path of the document to cr" | R19 |
| `memory_write.store` | tool-input-key | chunk-3xbbwbcr.js: "store:n().describe(" | R19 |
| `OfferChromeSetup.reason` | tool-input-key | chunk-706v46py.js: "reason:n().max(200).optional().describe("A sh" | R24 |
| `Projects.content` | tool-input-key | chunk-pd563078.js: "content:n().optional().describe(e),local_path:n().min(1).opt" | R18 |
| `Projects.edits` | tool-input-key | chunk-pd563078.js: "To=(e)=>e.extend({edits:n().min(1).optional().describe(" | R18 |
| `Projects.if_version` | tool-input-key | chunk-pd563078.js: "if_version:n().optional().describe("project_write to an exis" | R18 |
| `Projects.local_path` | tool-input-key | chunk-pd563078.js: "local_path:n().min(1).optional().describe(o),present_to_user" | R18 |
| `Projects.method` | tool-input-key | chunk-pd563078.js: "var bo=(e,o)=>Le({method:B(["project_info","project_read"," | R18 |
| `Projects.n` | tool-input-key | chunk-pd563078.js: "n:T().int().min(1).max(15).optional().describe("project_sear" | R18 |
| `Projects.original` | tool-input-key | chunk-pd563078.js: "original:M().optional().describe("project_read: true saves t" | R18 |
| `Projects.path` | tool-input-key | chunk-pd563078.js: "path:n().min(1).max(bQi).optional().describe(" | R18 |
| `Projects.present_to_user` | tool-input-key | chunk-pd563078.js: "present_to_user:M().optional().describe("project_write: true" | R18 |
| `Projects.query` | tool-input-key | chunk-pd563078.js: "query:n().min(1).optional().describe("project_search: knowle" | R18 |
| `propose_skills.proposals` | tool-input-key | chunk-5gpk7yzd.js: "proposals:P(u({name:n().min(1).describe('keba" | R22 |
| `PublishPlugin.description` | tool-input-key | chunk-qt883htc.js: "description:n().max(YKl).optional().describe(" | R21 |
| `PublishPlugin.destination` | tool-input-key | chunk-qt883htc.js: "destination:x("organization").optional().desc" | R21 |
| `PublishPlugin.path` | tool-input-key | chunk-qt883htc.js: "path:n().min(1).max(Ke).describe("The plugin'" | R21 |
| `PublishPlugin.question` | tool-input-key | chunk-qt883htc.js: "question:RZi().optional().describe("Leave out" | R21 |
| `PublishPlugin.replace` | tool-input-key | chunk-qt883htc.js: "replace:M().optional().describe("True only wh" | R21 |
| `PublishPlugin.shown` | tool-input-key | chunk-qt883htc.js: "shown:P(n().max(je)).max($e).optional().descr" | R21 |
| `PushNotification.message` | tool-input-key | chunk-wa3pvff1.js: "message:n().min(1).describe("The notification" | R26 |
| `PushNotification.status` | tool-input-key | chunk-wa3pvff1.js: "status:x("proactive").optional()})),E=f(()=>u" | R26 |
| `ReadCloudSession.before` | tool-input-key | chunk-706v46py.js: "before:n().regex(/^[1-9]\d{0,14}$/).optional(" | R11 |
| `ReadCloudSession.find` | tool-input-key | chunk-706v46py.js: "find:n().min(1).max(200).optional().describe(" | R11 |
| `ReadCloudSession.session_id` | tool-input-key | chunk-706v46py.js: "session_id:n().min(1).max(300).describe("The" | R11 |
| `RemoteTrigger.action` | tool-input-key | chunk-x036jae9.js: "action:B(["list","get","create","update","run" | R12 |
| `RemoteTrigger.body` | tool-input-key | chunk-x036jae9.js: "body:Te(n(),ce()).optional().describe("Requir" | R12 |
| `RemoteTrigger.cursor` | tool-input-key | chunk-x036jae9.js: "cursor:n().max(1024+ie).optional().describe(" | R12 |
| `RemoteTrigger.session_id` | tool-input-key | chunk-x036jae9.js: "session_id:n().regex(/^[\w-]+$/).optional().d" | R12 |
| `RemoteTrigger.trigger_id` | tool-input-key | chunk-x036jae9.js: "trigger_id:n().regex(/^[\w-]+$/).optional().d" | R12 |
| `SearchMcpRegistry.keywords` | tool-input-key | chunk-yy4gj6ra.js: "keywords:P(n().min(1).max(64)).min(1).max(8)." | R23 |
| `self_hosted_runner_get_pool.pool_id` | tool-input-key | chunk-gv6z86c7.js: "pool_id:fEt().describe("Tagged environment id" | R7 |
| `self_hosted_runner_list_runners.pool_id` | tool-input-key | chunk-gv6z86c7.js: "pool_id:fEt().describe("Tagged environment id" | R7 |
| `self_hosted_runner_list_secrets.pool_id` | tool-input-key | chunk-gv6z86c7.js: "pool_id:fEt().describe("Tagged environment id" | R7 |
| `self_hosted_runner_list_sessions.pool_id` | tool-input-key | chunk-gv6z86c7.js: "pool_id:fEt().describe("Tagged environment id" | R7 |
| `self_hosted_runner_list_sessions.status_filter` | tool-input-key | chunk-gv6z86c7.js: "status_filter:Nzs().optional().describe('Opti" | R7 |
| `self_hosted_runner_read_health.health_port` | tool-input-key | chunk-gv6z86c7.js: "health_port:T().int().optional().describe(" | R7 |
| `self_hosted_runner_read_metrics.health_port` | tool-input-key | chunk-gv6z86c7.js: "health_port:T().int().optional().describe(" | R7 |
| `self_hosted_runner_requeue_session.runner_id` | tool-input-key | chunk-gv6z86c7.js: "runner_id:fEt().describe("Tagged runner id (c" | R7 |
| `self_hosted_runner_requeue_session.session_id` | tool-input-key | chunk-gv6z86c7.js: "session_id:fEt().describe("Tagged session id" | R7 |
| `self_hosted_runner_spawn_local.base_dir` | tool-input-key | chunk-gv6z86c7.js: "base_dir:n().refine(z,x).optional().describe(" | R7 |
| `self_hosted_runner_spawn_local.capacity` | tool-input-key | chunk-gv6z86c7.js: "capacity:T().int().positive().optional().desc" | R7 |
| `self_hosted_runner_spawn_local.health_port` | tool-input-key | chunk-gv6z86c7.js: "health_port:T().int().optional().describe(" | R7 |
| `self_hosted_runner_spawn_local.log_path` | tool-input-key | chunk-gv6z86c7.js: "log_path:n().refine(z,x).optional().describe(" | R7 |
| `self_hosted_runner_spawn_local.secret_file_path` | tool-input-key | chunk-gv6z86c7.js: "secret_file_path:n().refine(z,x).describe("Pa" | R7 |
| `self_hosted_runner_tail_log.bytes` | tool-input-key | chunk-e373c4n5.js: "bytes:T().int().positive().optional().describ" | R7 |
| `self_hosted_runner_tail_log.log_path` | tool-input-key | chunk-e373c4n5.js: "log_path:Nzs().max(gIe).describe("Path to the" | R7 |
| `SendFeedback.area` | tool-input-key | chunk-706v46py.js: "area:n().optional().describe('Optional short" | R29 |
| `SendFeedback.details` | tool-input-key | chunk-706v46py.js: "details:n().min(1).describe(" | R29 |
| `SendFeedback.failure_mode` | tool-input-key | chunk-706v46py.js: "failure_mode:B(vZn).optional().describe("When" | R29 |
| `SendFeedback.task_category` | tool-input-key | chunk-706v46py.js: "task_category:B(EZn).optional().describe("Wha" | R29 |
| `SendFeedback.title` | tool-input-key | chunk-706v46py.js: "title:n().min(1).describe("Short, specific on" | R29 |
| `SendFeedback.type` | tool-input-key | chunk-706v46py.js: "type:B(bZn).describe("What kind of feedback t" | R29 |
| `SendToProject.attach_git_remote` | tool-input-key | chunk-56zj0e8g.js: "attach_git_remote:M().describe("Add this fold" | R18 |
| `SendToProject.project_id` | tool-input-key | chunk-56zj0e8g.js: "project_id:n().max(160).optional().describe(" | R18 |
| `SendToProject.project_name` | tool-input-key | chunk-56zj0e8g.js: "project_name:n().min(1).max(An).describe("Nam" | R18 |
| `SendToProject.proposal` | tool-input-key | chunk-56zj0e8g.js: "proposal:Nen().describe(" | R18 |
| `ShareOnboardingGuide.mode` | tool-input-key | chunk-706v46py.js: "mode:B(["check","update","create","delete"])." | R20 |
| `ShareOnboardingGuide.short_code` | tool-input-key | chunk-706v46py.js: "short_code:n().regex(/^[A-Za-z0-9_-]{1,64}$/)" | R20 |
| `SuggestConnectors.uuids` | tool-input-key | chunk-yc83x6z9.js: "uuids:P(n().min(1).max(64)).min(1).max(32).de" | R23 |
| `SuggestPluginInstall.contextLabel` | tool-input-key | chunk-cdj79em6.js: "contextLabel:n().max(128).describe("Short hea" | R21 |
| `SuggestPluginInstall.plugins` | tool-input-key | chunk-cdj79em6.js: "plugins:P(De()).min(1).max(16).describe("Plug" | R21 |
| `SuggestPluginInstall.trigger` | tool-input-key | chunk-cdj79em6.js: "trigger:Te()})),Be=f(()=>u({contextLabel:n()," | R21 |
| `SuggestSkills.contextLabel` | tool-input-key | chunk-cdj79em6.js: "contextLabel:n().max(128).optional(),trigger:" | R21 |
| `SuggestSkills.keywords` | tool-input-key | chunk-cdj79em6.js: "keywords:P(n().min(1).max(64)).min(1).max(8)." | R21 |
| `SuggestSkills.trigger` | tool-input-key | chunk-cdj79em6.js: "trigger:Te()})),lt=f(()=>A().extend({trigger:" | R21 |
| `/routines` | other | chunk-1p5983y6.js: "e","workflows"),z,!0),ue(Fe(O,".claude","routines"),z,!0),ue(Fe(O,".claude","output-styles"),!1,!0)" | R12 |

## Completeness

Searched, on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F14 takes the 19 root options of `chunk-ht86dyvc.js` whose effect is a hosted capability (Remote Control, cloud Sessions and environments, teleport, the serve-only helper, artifacts, the browser and the file download), and 14 options of its subcommands: 9 of `ultrareview`, 2 of `gateway`, 2 of `design-login` and 1 of `edit-chrome-settings`. Four of them (`gateway --config`, `design-login --json`, `edit-chrome-settings --json` and the hidden `ultrareview` options `--list`, `--output`, `--max-cost` and `--review-md`) are a `.requiredOption(` or a hidden `new wi(` inside a subcommand, found by reading the subcommand's registration. The root option `--remote` is the cloud Session's; the option `--remote <name>` of `plugin tag` is F10's. `mcp add --web` and `mcp serve --session-tunnel` are F11's.
- `subcommand`: 77 `.command(` lines. F14 takes `remote-control`, `remote-control-only-plugins`, `ultrareview`, `gateway`, `design-login` and `edit-chrome-settings`.
- `slash-command`: 101 names. F14 takes 24 of them: `/__remote-workflow`, `/access`, `/artifacts`, `/autofix-pr`, `/bug`, `/cloud-plugins`, `/design-consent`, `/design-login`, `/design-revoke`, `/feedback`, `/install-github-app`, `/install-slack-app`, `/mobile`, `/passes`, `/privacy-settings`, `/remote-control`, `/remote-env`, `/session`, `/teleport`, `/ultraplan`, `/ultrareview`, `/use-case`, `/voice` and `/web-setup`. Six more were found by reading the files that `rg -l 'type:"(local|local-jsx|prompt)"' .` lists and the registrations near them: `/chrome`, whose `name` comes before its `type`; `/stickers` and `/radio`, built by a helper that adds the type; and `/design`, `/slides` and `/claude-in-chrome`, registered as bundled commands (spec D7). The enterprise stand-ins of `/ultraplan`, `/ultrareview`, `/teleport`, `/remote-control` and `/autofix-pr` in `chunk-949tvmgd.js` carry the same names and are not separate items. `/schedule` and `/daemon` are F12's; `/desktop`, `/ide`, `/copy` and `/terminal-setup` are F13's.
- `keybinding-action`: 178 strings. None is F14's; `voice:pushToTalk` and `app:openArtifact` are F02's (f02/R68, f02/R69).
- `setting-key`: 237 members. F14 takes 16: the members whose description names Remote Control, cloud Sessions, remote tools or message receipts, artifacts, the browser, voice, the account's synced plugins and skills, feedback drafts, the admin console organizations or the OpenTelemetry headers helper. The nested members of `remote`, `remoteControl`, `remoteTools` and `voice` are not `()=>` members and are not in the search's output. `allowAllClaudeAiMcps` and `disableClaudeAiConnectors` are F11's; `agentPushNotifEnabled`, `inputNeededNotifEnabled` and `feedbackSurveyRate` are F02's; `forceLoginOrgUUID` and `gatewayInternalNetworks` concern sign-in (F04).
- `env-var`: 1427 registry names and 390 `process.env` names. F14 takes 284 names by the filter of spec D8: 233 registry names and 51 names found only by the second command.
- `hook-event`: 35 names. None is F14's.
- `tool`: 52 files and 93 definitions. F14 takes 37 of them, the tools of the vendor's hosted services with PushNotification and propose_skills (spec, "Ownership in this family"). Their names were resolved from the `name:` variable of each definition. ArtifactCheck is a 38th: its `searchHint` is a function, so the search does not return it, and it was found by the tool list of `chunk-apeq4vjx.js` (`[DU,w("tools:ArtifactCheck")]`) and its definition in `chunk-z9depvrm.js`.
- `tool-input-key`: read from the input schema (the strict object `Le({...})` defined before each tool definition in its chunk) of 30 of the 38 tools, 82 keys. The reader took the last definition of the schema variable before the tool, because minified chunks reuse variable names. The R10 verification added 37 keys of five more tools, 119 keys in all: Projects (10, from the builder `bo` and its `edits` extension in `chunk-pd563078.js`), ArtifactComments (8), ArtifactData (12) and ArtifactCheck (2), from the builders `te`, `se` and `ne` of `chunk-68anj0wf.js` that their `inputSchema` variables `rKl`, `sKl` and `iKl` call, and Artifact (5, from the inputs the reference builds for it in `chunk-ce30gv6s.js` and `chunk-qg1mcwy3.js`). The keys that a builder adds only under a condition (`ArtifactComments.replies`, `ArtifactData.field`, `ArtifactData.out_dir`, `ArtifactCheck.url`) are listed.
- `message-subtype`: 83 and 5. None is F14's; they are F01's (the hosted records are f01/R39).
- `control-subtype`: 111 and 177. None is F14's; they are F11's.
- `other`: not read for F14 (see below).

The changes up to 2.1.358 were read on 2027-01-01 (product-parity/D50): the 142 changelog entries of this family, the strings of the executable and the tool types.

- Added under R32: two new switches, and 14 `OTEL_*` names that the survey of 2.1.337 missed. The certificate variables also have a form for each signal, such as `OTEL_EXPORTER_OTLP_TRACES_CERTIFICATE`, which ticket 05 reads with them.
- Names of 2.1.337 that the strings of 2.1.358 do not hold: `/design-consent` and `/design-revoke` (R36), `CLAUDE_BRIDGE_REATTACH_GROUPING` (R1), `CLAUDE_CODE_CCR_AFFINITY_KEY` (R3), `ULTRAPLAN_PROMPT_FILE` (R40), `CLAUDE_CODE_DISABLE_VITALS_EMITTER` and `VITALS_EMITTER_BIN` (R38), and `CLAUDE_CODE_AMBER_ASTROLABE`, `CLAUDE_CODE_BASALT_COVE`, `CLAUDE_CODE_CRYPTIC_HORIZON` and `CLAUDE_CODE_GORSE_PLOVER` (R42). All their rows are deferred or withdrawn, so no run confirms them now. The host spec does it for R1, R3 and R40.
- `/design-sync` publishes only to Design System artifacts since 2.1.349 (R41).
- The published types of 2.1.358 no longer hold `AppifactRepl`, `ClaudeDesign`, `ReadCloudSession` and `SendFeedback`, while its strings still do. The new entries about deferred rows (Remote Control, cloud Sessions, the self-hosted runner, artifacts, the gateway) were read and change no row.

Not reached:

- The whole input schema of Artifact: the tool registered in `chunk-yx0ap946.js` has no `inputSchema`, and its actions map to the tools of an artifacts tool server that the reference adds at start (`chunk-d543djkz.js`: "Artifacts MCP server not added"), so the reference states only the five keys it builds itself. SendToProjectContext, ReadNotifications and ShowOnboardingRolePicker showed no input key. The reader's choice of schema was checked by eye for DesignSync, memory_write, SendToProject, SuggestPluginInstall, RemoteTrigger, AppifactRepl and ReadCloudSession, whose schema sits far from the definition; the others were not checked one by one.
- The env-var names outside the filter of spec D8 were not read one by one. Left out on purpose: the names of the host-program candidates of F13 (`CLAUDE_CODE_HOST_*`, `CLAUDE_ARTIFACT_HOST_GRANT`), except the gateway and remote-tools names that F14's groups hold; the names in other families' drafts (`ENABLE_CLAUDEAI_MCP_SERVERS` and `CLAUDE_CODE_MCP_CONNECTOR_PREWAIT_MS`, F11; `CLAUDE_BG_GATEWAY_WITHHELD`, `CLAUDE_CODE_SPAWNED_BY_SERVER`, `CLAUDE_CODE_HOLD_REPORT_PARK_AT_INIT`, F12); and fourteen names whose effect was not traced: `CLAUDE_CODE_BRIEF_UPLOAD`, `CLAUDE_CODE_GATEWAY_HINT_HEADERS`, `CLAUDE_CODE_STARTER_MAY_HOLD_CONNECTOR_FILE`, `CLAUDE_CODE_TOOL_PICTURE_SERVERS`, `CLAUDE_CODE_UPLOADS_KEPT_IN`, `CLAUDE_SERVE_DRAIN_TIMEOUT_MS`, `CLAUDE_CODE_REPORT_FINDINGS`, `CLAUDE_CODE_FETCH_PERSONAL_CLOUD_CONFIGURATION` and the six `CLAUDE_CODE_USER_DELEGATED_SESSION*` names.
- The gates of the `deferred` commands were read only far enough to tell a vendor-only flag (spec D5) from a sign-in or policy gate; the commands behind a policy key of the vendor's account were kept `deferred`.
- The `other` kind: the dialog and result strings of the hosted commands, the gateway's messages and the cloud Session's error texts were not listed. The bundled skills that serve artifacts and the design product (`artifact-capabilities`, `artifact-diagramming`, `artifact-design`, `design-sync`) are not command descriptors and were not listed; they are bundled skills, the subject of F10's search.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 174 rows here (4 `option`, 7 `slash-command`, 6 `setting-key`, 156 `env-var`, 1 `other`) under R2, R7, R12, R15, R16, R20, R35, R38, R42, R43. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
