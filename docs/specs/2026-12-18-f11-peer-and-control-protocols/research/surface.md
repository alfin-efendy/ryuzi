# Surface: F11 Peer and control protocols

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F11, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--await-claim` | option | chunk-ht86dyvc.js: "new wi("--await-claim","Start as a pre-warmed spare for an SDK host" | R55 |
| `--await-initialize` | option | chunk-ht86dyvc.js: "new wi("--await-initialize","Read the initialize control request from stdin during startup" | R41 |
| `--channels` | option | chunk-ht86dyvc.js: "new wi("--channels <servers...>","MCP servers whose channel notifications (inbound push)" | R33 |
| `--dangerously-load-development-channels` | option | chunk-ht86dyvc.js: "new wi("--dangerously-load-development-channels <servers...>","Load channel servers not on the approved allowlist" | R33 |
| `--initialize-fields` | option | chunk-ht86dyvc.js: "new wi("--initialize-fields <names>","Read these fields of the initialize control request" | R41 |
| `--mcp-config` | option | chunk-ht86dyvc.js: ".option("--mcp-config <configs...>","Load MCP servers from JSON files or strings" | R1 |
| `--sdk-url` | option | chunk-ht86dyvc.js: "new wi("--sdk-url <url>","Use remote WebSocket endpoint for SDK I/O streaming" | R58 |
| `--strict-mcp-config` | option | chunk-ht86dyvc.js: ".option("--strict-mcp-config","Only use MCP servers from --mcp-config, ignoring all other" | R2 |
| `mcp add --callback-port` | option | chunk-4nc4k4gj.js: ".option("--callback-port <port>","Fixed port for OAuth callback" | R25 |
| `mcp add --client-id` | option | chunk-4nc4k4gj.js: ".option("--client-id <clientId>","OAuth client ID for HTTP/SSE servers"" | R25 |
| `mcp add --client-secret` | option | chunk-4nc4k4gj.js: ".option("--client-secret","Prompt for OAuth client secret (or set MCP_CLIENT_SECRET env var)").option("--callback-port" | R25 |
| `mcp add --env / -e` | option | chunk-4nc4k4gj.js: ".option("-e, --env <env...>","Set environment variables (e.g. -e KEY=value)"" | R25 |
| `mcp add --header / -H` | option | chunk-4nc4k4gj.js: ".option("-H, --header <header...>",'Set headers for HTTP/SSE servers" | R25 |
| `mcp add --scope / -s` | option | chunk-4nc4k4gj.js: ".option("-s, --scope <scope>","Configuration scope (local, user, or project)","local").option("-t, --transport" | R25 |
| `mcp add --transport / -t` | option | chunk-4nc4k4gj.js: ".option("-t, --transport <transport>","Transport type (stdio, sse, http). Defaults to stdio."" | R25 |
| `mcp add --web` | option | chunk-4nc4k4gj.js: "new wi("--web","Add the server to claude.ai as a connector" | R34 |
| `mcp add --xaa` | option | chunk-4nc4k4gj.js: "new wi("--xaa","Enable XAA (SEP-990) for this server" | R24 |
| `mcp add-from-claude-desktop --scope / -s` | option | chunk-4nc4k4gj.js: "Import MCP servers from Claude Desktop (Mac and WSL only)").option("-s, --scope <scope>"" | R30 |
| `mcp add-json --client-secret` | option | chunk-4nc4k4gj.js: ""local").option("--client-secret","Prompt for OAuth client secret" | R26 |
| `mcp add-json --scope / -s` | option | chunk-4nc4k4gj.js: ".command("add-json <name> <json>").description("Add an MCP server (stdio, SSE, HTTP, or WebSocket)" | R26 |
| `mcp login --no-browser` | option | chunk-4nc4k4gj.js: ".option("--no-browser","Print the authorization URL instead of opening a browser" | R23 |
| `mcp remove --scope / -s` | option | chunk-4nc4k4gj.js: ".command("remove <name>").description("Remove an MCP server").option("-s, --scope <scope>"" | R28 |
| `mcp serve --debug / -d` | option | chunk-4nc4k4gj.js: ".option("-d, --debug","Enable debug mode",()=>!0)" | R36 |
| `mcp serve --port` | option | chunk-4nc4k4gj.js: ".option("--port <port>","Port to listen on with --transport http" | R37 |
| `mcp serve --result-format` | option | chunk-4nc4k4gj.js: "new wi("--result-format <format>","Tool result content: raw (JSON of the tool output)" | R37 |
| `mcp serve --session-tunnel` | option | chunk-4nc4k4gj.js: ".option("--session-tunnel","With --transport http --port 28471: dial the session tunnel" | R38 |
| `mcp serve --transport` | option | chunk-4nc4k4gj.js: "new wi("--transport <transport>","Transport for MCP JSON-RPC").choices(["stdio","http"])" | R37 |
| `mcp serve --verbose` | option | chunk-4nc4k4gj.js: ".option("--verbose","Override the verbose setting"" | R36 |
| `mcp xaa login --force` | option | chunk-4nc4k4gj.js: ".option("--force","Ignore any cached id_token and re-login" | R24 |
| `mcp xaa login --id-token` | option | chunk-4nc4k4gj.js: ".option("--id-token <jwt>","Write this pre-obtained id_token directly to cache" | R24 |
| `mcp xaa setup --callback-port` | option | chunk-4nc4k4gj.js: ".option("--callback-port <port>","Fixed loopback callback port" | R24 |
| `mcp xaa setup --client-id` | option | chunk-4nc4k4gj.js: ".requiredOption("--client-id <id>","Claude Code's client_id at the IdP")" | R24 |
| `mcp xaa setup --client-secret` | option | chunk-4nc4k4gj.js: ".option("--client-secret","Read IdP client secret from MCP_XAA_IDP_CLIENT_SECRET env var")" | R24 |
| `mcp xaa setup --issuer` | option | chunk-4nc4k4gj.js: ".requiredOption("--issuer <url>","IdP issuer URL (OIDC discovery)")" | R24 |
| `mcp add-from-claude-desktop` | subcommand | chunk-4nc4k4gj.js: ".command("add-from-claude-desktop").description("Import MCP servers from Claude Desktop" | R30 |
| `mcp add-json` | subcommand | chunk-4nc4k4gj.js: ".command("add-json <name> <json>").description("Add an MCP server" | R26 |
| `mcp add` | subcommand | chunk-4nc4k4gj.js: ".command("add <name> <commandOrUrl> [args...]").summary("Add an MCP server")" | R25 |
| `mcp get` | subcommand | chunk-4nc4k4gj.js: ".command("get <name>").description("Get details about an MCP server." | R27 |
| `mcp list` | subcommand | chunk-4nc4k4gj.js: ".command("list").description("List configured MCP servers." | R27 |
| `mcp login` | subcommand | chunk-4nc4k4gj.js: ".command("login <name>").description("Authenticate with an MCP server" | R23 |
| `mcp logout` | subcommand | chunk-4nc4k4gj.js: ".command("logout <name>").description("Clear stored OAuth credentials for an MCP server")" | R23 |
| `mcp remove` | subcommand | chunk-4nc4k4gj.js: ".command("remove <name>").description("Remove an MCP server")" | R28 |
| `mcp reset-project-choices` | subcommand | chunk-4nc4k4gj.js: ".command("reset-project-choices").description("Reset all approved and rejected project-scoped" | R29 |
| `mcp serve` | subcommand | chunk-4nc4k4gj.js: ".command("serve").description("Start the Claude Code MCP server" | R36 |
| `mcp xaa clear` | subcommand | chunk-4nc4k4gj.js: ".command("clear").description("Clear the IdP connection config and cached id_token")" | R24 |
| `mcp xaa login` | subcommand | chunk-4nc4k4gj.js: ".command("login").description("Cache an IdP id_token so XAA-enabled MCP servers" | R24 |
| `mcp xaa setup` | subcommand | chunk-4nc4k4gj.js: ".command("setup").description("Configure the IdP connection" | R24 |
| `mcp xaa show` | subcommand | chunk-4nc4k4gj.js: ".command("show").description("Show the current IdP connection config")" | R24 |
| `mcp xaa` | subcommand | chunk-4nc4k4gj.js: ".command("xaa").description("Manage the XAA (SEP-990) IdP connection")" | R24 |
| `mcp` | subcommand | chunk-4nc4k4gj.js: ".command("mcp").description("Configure and manage MCP servers")" | R27 |
| `/mcp` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"mcp",description:"Manage MCP servers",immediate:!0" | R21 |
| `allowAllClaudeAiMcps` | setting-key | chunk-w5hzhzjk.js: "allowAllClaudeAiMcps:()=>M().optional().describe("When true (and set in managed settings), claude.ai cloud MCP connector" | R34 |
| `allowedChannelPlugins` | setting-key | chunk-w5hzhzjk.js: "allowedChannelPlugins:()=>P(Wi()).optional().describe("Managed-org allowlist of channel plugins. When set, " | R33 |
| `allowedMcpServers` | setting-key | chunk-w5hzhzjk.js: "allowedMcpServers:()=>fe(()=>P(iUi())).describe("Enterprise allowlist of the MCP servers users may use. Governs servers" | R31 |
| `channelsEnabled` | setting-key | chunk-w5hzhzjk.js: "channelsEnabled:()=>M().optional().describe("Managed-org opt-in for channel notifications (MCP servers with the cla" | R33 |
| `deniedMcpServers` | setting-key | chunk-w5hzhzjk.js: "deniedMcpServers:()=>fe(()=>P(aUi())).describe(" | R31 |
| `desktopMcpServersListScope` | setting-key | chunk-w5hzhzjk.js: "desktopMcpServersListScope:()=>n().optional().catch("all" | R32 |
| `disableClaudeAiConnectors` | setting-key | chunk-w5hzhzjk.js: "disableClaudeAiConnectors:()=>M().optional().describe("When true in any settings source, claude.ai MCP cloud connectors are n" | R34 |
| `disableDirectMcpSkills` | setting-key | chunk-w5hzhzjk.js: "disableDirectMcpSkills:()=>M().optional().describe("When true in managed settings, Claude Code lists and loads no skill of" | R31 |
| `disabledMcpjsonServers` | setting-key | chunk-w5hzhzjk.js: "disabledMcpjsonServers:()=>P(n()).optional().describe("List of rejected MCP servers from .mcp.json" | R4 |
| `disableLocalMcpServers` | setting-key | chunk-w5hzhzjk.js: "disableLocalMcpServers:()=>M().optional().describe("@internal When true in an administrator's managed settings (not HKCU o" | R31 |
| `disableMcpEvents` | setting-key | strings 2.1.358: "When true in managed settings, Claude Code subscribes to no MCP events" | R62 |
| `enableAllProjectMcpServers` | setting-key | chunk-w5hzhzjk.js: "enableAllProjectMcpServers:()=>M().optional().describe("Whether to automatically approve all MCP servers in the project" | R4 |
| `enabledMcpjsonServers` | setting-key | chunk-w5hzhzjk.js: "enabledMcpjsonServers:()=>P(n()).optional().describe("List of approved MCP servers from .mcp.json" | R4 |
| `managedMcpServers` | setting-key | chunk-w5hzhzjk.js: "managedMcpServers:()=>fe(()=>Te(n().refine(an,{error:rn}),Kt(),{error:Bt})).describe(" | R31 |
| `xaaIdp` | setting-key | chunk-w5hzhzjk.js: "xaaIdp:()=>u({issuer:n().url().describe("IdP issuer URL for OIDC discovery" | R24 |
| `ALLOW_ANT_COMPUTER_USE_MCP` | env-var | chunk-gw03y702.js: "ALLOW_ANT_COMPUTER_USE_MCP:()=>ii" | R39 |
| `CLAUDE_AGENT_SDK_CLIENT_APP` | env-var | chunk-gw03y702.js: "CLAUDE_AGENT_SDK_CLIENT_APP:()=>Mc" | R54 |
| `CLAUDE_AGENT_SDK_DISABLE_MCP_MANIFESTS` | env-var | chunk-gw03y702.js: "CLAUDE_AGENT_SDK_DISABLE_MCP_MANIFESTS:()=>ai" | R39 |
| `CLAUDE_AGENT_SDK_MCP_NO_PREFIX` | env-var | chunk-gw03y702.js: "CLAUDE_AGENT_SDK_MCP_NO_PREFIX:()=>Bi" | R47 |
| `CLAUDE_AGENT_SDK_VERSION` | env-var | chunk-gw03y702.js: "CLAUDE_AGENT_SDK_VERSION:()=>ac" | R54 |
| `CLAUDE_CODE_AWAIT_FIRST_MESSAGE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AWAIT_FIRST_MESSAGE:()=>_N" | R39 |
| `CLAUDE_CODE_DISABLE_BOOT_IDLE_REPORT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BOOT_IDLE_REPORT:()=>lO" | R39 |
| `CLAUDE_CODE_DISABLE_FEATURE_FLAGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_FEATURE_FLAGS:()=>xe" | R39 |
| `CLAUDE_CODE_DISABLE_MCP_INDEX_ROOM_COUNT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MCP_INDEX_ROOM_COUNT:()=>qr" | R39 |
| `CLAUDE_CODE_EAGER_FLUSH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EAGER_FLUSH:()=>na" | R39 |
| `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS:()=>vi" | R54 |
| `CLAUDE_CODE_EMIT_STARTUP_TIMING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EMIT_STARTUP_TIMING:()=>hi" | R39 |
| `CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES:()=>Xi" | R39 |
| `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS:()=>Qs" | R20 |
| `CLAUDE_CODE_ENABLE_XAA` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_XAA:()=>rn" | R24 |
| `CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS:()=>sp" | R55 |
| `CLAUDE_CODE_ENTRYPOINT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENTRYPOINT:()=>ep" | R54 |
| `CLAUDE_CODE_EXIT_AFTER_STOP_DELAY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EXIT_AFTER_STOP_DELAY:()=>HN" | R39 |
| `CLAUDE_CODE_EXPERIMENTAL_MCP_EVENTS` | env-var | strings 2.1.358: "CLAUDE_CODE_EXPERIMENTAL_MCP_EVENTS" | R62 |
| `CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS:()=>yU" | R39 |
| `CLAUDE_CODE_MAX_MCP_DESCRIPTION_LENGTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_MCP_DESCRIPTION_LENGTH:()=>$l" | R17 |
| `CLAUDE_CODE_MCP_ALLOWLIST_ENV` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_ALLOWLIST_ENV:()=>Jp" | R31 |
| `CLAUDE_CODE_MCP_ALWAYS_LOAD_JOIN_BEFORE_INPUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_ALWAYS_LOAD_JOIN_BEFORE_INPUT:()=>kl" | R12 |
| `CLAUDE_CODE_MCP_APPS_HOST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_APPS_HOST:()=>Zl" | R35 |
| `CLAUDE_CODE_MCP_APPS_NO_TOOL_ROUTE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_APPS_NO_TOOL_ROUTE:()=>Jl" | R35 |
| `CLAUDE_CODE_MCP_CONNECTOR_PREWAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_CONNECTOR_PREWAIT_MS:()=>Wl" | R34 |
| `CLAUDE_CODE_MCP_MEMORY_CGROUP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_MEMORY_CGROUP:()=>TN" | R39 |
| `CLAUDE_CODE_MCP_NO_REDIAL_AFTER_POLICY_REFUSAL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_NO_REDIAL_AFTER_POLICY_REFUSAL:()=>Xl" | R12 |
| `CLAUDE_CODE_MCP_PREWAIT_SERVERS_MS_BY_NAME` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_PREWAIT_SERVERS_MS_BY_NAME:()=>Vl" | R12 |
| `CLAUDE_CODE_MCP_PREWAIT_SERVERS_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_PREWAIT_SERVERS_MS:()=>vl" | R12 |
| `CLAUDE_CODE_MCP_PREWAIT_SERVERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_PREWAIT_SERVERS:()=>yl" | R12 |
| `CLAUDE_CODE_MCP_REGISTRY_FETCH_AT_STARTUP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_REGISTRY_FETCH_AT_STARTUP:()=>GC" | R34 |
| `CLAUDE_CODE_MCP_STARTUP_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_STARTUP_WAIT_MS:()=>Yl" | R12 |
| `CLAUDE_CODE_MCP_START_AFTER_RESUME_LOAD` | env-var | strings 2.1.358: "CLAUDE_CODE_MCP_START_AFTER_RESUME_LOAD" | R12 |
| `CLAUDE_CODE_MCP_TOOL_DISCOVERY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_TOOL_DISCOVERY:()=>zl" | R17 |
| `CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT:()=>dl" | R12 |
| `CLAUDE_CODE_NONBLOCKING_STDOUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NONBLOCKING_STDOUT:()=>pD" | R39 |
| `CLAUDE_CODE_SDK_HAS_QUIET_SESSIONS_ASK` | env-var | strings 2.1.358: "asked only of a host that also set CLAUDE_CODE_SDK_HAS_QUIET_SESSIONS_ASK" | R53 |
| `CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT:()=>fl" | R47 |
| `CLAUDE_CODE_SDK_READS_SESSION_STATE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SDK_READS_SESSION_STATE:()=>Vi" | R54 |
| `CLAUDE_CODE_SDK_READS_STARTUP_MARKS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SDK_READS_STARTUP_MARKS:()=>wi" | R54 |
| `CLAUDE_CODE_SKIP_MCP_DEBUG_LOG_FILES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_MCP_DEBUG_LOG_FILES:()=>hl" | R39 |
| `CLAUDE_CODE_SPARE_DEFER_ALL_MCP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SPARE_DEFER_ALL_MCP:()=>gl" | R39 |
| `CLAUDE_CODE_STARTER_MAY_HOLD_CONNECTOR_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STARTER_MAY_HOLD_CONNECTOR_FILE:()=>WC" | R34 |
| `CLAUDE_CODE_STARTUP_FAILURE_RESULTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STARTUP_FAILURE_RESULTS:()=>zp" | R39 |
| `CLAUDE_CODE_TEE_SDK_STDOUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TEE_SDK_STDOUT:()=>g_" | R58 |
| `CLAUDE_CODE_TERMINAL_MCP_TOOLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TERMINAL_MCP_TOOLS:()=>sI" | R17 |
| `CLAUDE_CODE_TOOL_PICTURE_SERVERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TOOL_PICTURE_SERVERS:()=>AI" | R39 |
| `DEBUG_CLAUDE_AGENT_SDK` | env-var | chunk-gw03y702.js: "DEBUG_CLAUDE_AGENT_SDK:()=>b_" | R39 |
| `ENABLE_CLAUDEAI_MCP_SERVERS` | env-var | chunk-gw03y702.js: "ENABLE_CLAUDEAI_MCP_SERVERS:()=>tA" | R34 |
| `ENABLE_MCP_LARGE_OUTPUT_FILES` | env-var | chunk-gw03y702.js: "ENABLE_MCP_LARGE_OUTPUT_FILES:()=>sA" | R16 |
| `MAX_MCP_OUTPUT_TOKENS` | env-var | chunk-gw03y702.js: "MAX_MCP_OUTPUT_TOKENS:()=>uM" | R16 |
| `MCP_CLIENT_SECRET` | env-var | chunk-gw03y702.js: "MCP_CLIENT_SECRET:()=>Io" | R22 |
| `MCP_CONNECT_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "MCP_CONNECT_TIMEOUT_MS:()=>ll" | R12 |
| `MCP_CONNECTION_NONBLOCKING` | env-var | chunk-gw03y702.js: "MCP_CONNECTION_NONBLOCKING:()=>xN" | R12 |
| `MCP_DISCOVERY_CACHE_MAX_STALE_S` | env-var | chunk-gw03y702.js: "MCP_DISCOVERY_CACHE_MAX_STALE_S:()=>Ml" | R12 |
| `MCP_DISCOVERY_CACHE_STRIKES` | env-var | chunk-gw03y702.js: "MCP_DISCOVERY_CACHE_STRIKES:()=>al" | R12 |
| `MCP_DISCOVERY_CACHE_TTL_S` | env-var | chunk-gw03y702.js: "MCP_DISCOVERY_CACHE_TTL_S:()=>Bl" | R12 |
| `MCP_DISCOVERY_CACHE` | env-var | chunk-gw03y702.js: "MCP_DISCOVERY_CACHE:()=>Pl" | R12 |
| `MCP_OAUTH_CALLBACK_PORT` | env-var | chunk-gw03y702.js: "MCP_OAUTH_CALLBACK_PORT:()=>ul" | R22 |
| `MCP_OAUTH_CLIENT_METADATA_URL` | env-var | chunk-gw03y702.js: "MCP_OAUTH_CLIENT_METADATA_URL:()=>ei" | R22 |
| `MCP_PROTOCOL_NEGOTIATION` | env-var | chunk-gw03y702.js: "MCP_PROTOCOL_NEGOTIATION:()=>bl" | R12 |
| `MCP_REMOTE_SERVER_CONNECTION_BATCH_SIZE` | env-var | chunk-gw03y702.js: "MCP_REMOTE_SERVER_CONNECTION_BATCH_SIZE:()=>Hl" | R12 |
| `MCP_SDK_GENERATION` | env-var | chunk-gw03y702.js: "MCP_SDK_GENERATION:()=>ml" | R39 |
| `MCP_SERVER_CONNECTION_BATCH_SIZE` | env-var | chunk-gw03y702.js: "MCP_SERVER_CONNECTION_BATCH_SIZE:()=>Gl" | R12 |
| `MCP_TIMEOUT` | env-var | chunk-gw03y702.js: "MCP_TIMEOUT:()=>Cbl" | R12 |
| `MCP_TOOL_TIMEOUT` | env-var | chunk-gw03y702.js: "MCP_TOOL_TIMEOUT:()=>Fl" | R12 |
| `MCP_TRUNCATION_PROMPT_OVERRIDE` | env-var | chunk-gw03y702.js: "MCP_TRUNCATION_PROMPT_OVERRIDE:()=>si" | R16 |
| `MCP_XAA_IDP_CLIENT_SECRET` | env-var | chunk-gw03y702.js: "MCP_XAA_IDP_CLIENT_SECRET:()=>io" | R24 |
| `SDK_NATIVE_BIN` | env-var | chunk-gw03y702.js: "SDK_NATIVE_BIN:()=>Di" | R39 |
| `ListMcpResourcesTool` | tool | chunk-rk6sjbvx.js: "aliases:["ListMcpResources"],searchHint:"list resources from connected MCP servers" | R19 |
| `McpEvents` | tool | sdk-tools.d.ts 2.1.358: "McpEvents: {" | R62 |
| `ReadMcpResourceDirTool` | tool | chunk-rk6sjbvx.js: "aliases:["ReadMcpResourceDir"],searchHint:"list the children of an MCP directory resource" | R19 |
| `ReadMcpResourceTool` | tool | chunk-rk6sjbvx.js: "aliases:["ReadMcpResource"],searchHint:"read a specific MCP resource by URI" | R19 |
| `ReadWidgetContext` | tool | chunk-706v46py.js: "name:iIn,searchHint:"read the state an MCP App view shared" | R35 |
| `read_app_message` | tool | sdk-tools.d.ts 2.1.358: "read_app_message: {" | R35 |
| `RefreshMcpTools` | tool | chunk-706v46py.js: "name:XL,searchHint:"refresh or re-sync tool lists from connected MCP servers" | R20 |
| `ListMcpResourcesTool.server` | tool-input-key | chunk-rk6sjbvx.js: "server:n().optional().describe("Optional server name to filter resources by")" | R19 |
| `McpEvents.arguments` | tool-input-key | sdk-tools.d.ts 2.1.358: "arguments?: {}" | R62 |
| `McpEvents.delivery` | tool-input-key | sdk-tools.d.ts 2.1.358: "delivery?: "push"" | R62 |
| `McpEvents.description` | tool-input-key | sdk-tools.d.ts 2.1.358: "description?: string" | R62 |
| `McpEvents.event` | tool-input-key | sdk-tools.d.ts 2.1.358: "event?: string" | R62 |
| `McpEvents.server` | tool-input-key | sdk-tools.d.ts 2.1.358: "server?: string" | R62 |
| `McpEvents.timeout_ms` | tool-input-key | sdk-tools.d.ts 2.1.358: "timeout_ms?: number" | R62 |
| `ReadMcpResourceDirTool.server` | tool-input-key | chunk-rk6sjbvx.js: "server:n().describe("The MCP server name"),uri:n().describe("The directory resource URI to list")" | R19 |
| `ReadMcpResourceDirTool.uri` | tool-input-key | chunk-rk6sjbvx.js: "uri:n().describe("The directory resource URI to list")" | R19 |
| `ReadMcpResourceTool.server` | tool-input-key | chunk-rk6sjbvx.js: "server:n().describe("The MCP server name"),uri:n().describe("The resource URI to read")" | R19 |
| `ReadMcpResourceTool.uri` | tool-input-key | chunk-rk6sjbvx.js: "uri:n().describe("The resource URI to read")" | R19 |
| `ReadWidgetContext.widget_id` | tool-input-key | chunk-706v46py.js: "widget_id:n().optional().describe("A widget_id as a reminder or an earlier answer named it" | R35 |
| `read_app_message.widget_id` | tool-input-key | sdk-tools.d.ts 2.1.358: "widget_id?: string" | R35 |
| `RefreshMcpTools.server` | tool-input-key | chunk-706v46py.js: "server:n().optional().describe("Optional server name: refresh only this server." | R20 |
| `apply_flag_settings` | control-subtype | chunk-9p64a4yc.js: "subtype:x("apply_flag_settings"),settings:Te(n(),ce())}).describe(" | R48 |
| `background_tasks` | control-subtype | chunk-9p64a4yc.js: "subtype:x("background_tasks"),tool_use_id:n().optional().describe(" | R51 |
| `can_use_tool` | control-subtype | chunk-9p64a4yc.js: "subtype:x("can_use_tool"),tool_name:n(),mcp_server:aKn().optional" | R43 |
| `cancel_async_message` | control-subtype | chunk-9p64a4yc.js: "subtype:x("cancel_async_message"),message_uuid:n()}).describe(" | R50 |
| `channel_enable` | control-subtype | chunk-reem340j.js: "request({subtype:"channel_enable",serverName:e})})}async mcpAut" | R33 |
| `claim_session` | control-subtype | chunk-9p64a4yc.js: "subtype:x("claim_session"),cwd:n().describe(" | R55 |
| `claude_authenticate` | control-subtype | chunk-reem340j.js: "request({subtype:"claude_authenticate",loginWithClaudeAi:e,consolePr" | R52 |
| `claude_oauth_callback` | control-subtype | chunk-reem340j.js: "request({subtype:"claude_oauth_callback",authorizationCode:e,state:s})" | R52 |
| `claude_oauth_wait_for_completion` | control-subtype | chunk-reem340j.js: "request({subtype:"claude_oauth_wait_for_completion"})).response}async mcpServerSt" | R52 |
| `comparison_fork` | control-subtype | chunk-9p64a4yc.js: "subtype:x("comparison_fork"),comparison_id:n(),turn_event_uuid:n().d" | R55 |
| `decide_held_peer_message` | control-subtype | chunk-9p64a4yc.js: "subtype:x("decide_held_peer_message"),hold_id:n().describe(" | R55 |
| `dictate` | control-subtype | chunk-9p64a4yc.js: "subtype:x("dictate"),op:B([" | R57 |
| `elicitation` | control-subtype | chunk-9p64a4yc.js: "subtype:x("elicitation"),mcp_server_name:n(),message:n(),mode:B(" | R15 |
| `end_session` | control-subtype | chunk-5f0wj1vf.js: "request:{subtype:"end_session",reason:Yms}})+" | R50 |
| `error` | control-subtype | chunk-9p64a4yc.js: "subtype:x("error"),request_id:n().describe(" | R40 |
| `export_conversation` | control-subtype | chunk-9p64a4yc.js: "subtype:x("export_conversation")}).describe(" | R55 |
| `file_suggestions` | control-subtype | chunk-9p64a4yc.js: "subtype:x("file_suggestions"),query:n()}).describe(" | R50 |
| `generate_session_title` | control-subtype | chunk-7efwbsvy.js: "send({subtype:"generate_session_title",description:" | R50 |
| `get_binary_version` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_binary_version")}).describe(" | R58 |
| `get_chrome_browsers` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_chrome_browsers")}).describe(" | R57 |
| `get_chrome_dialog` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_chrome_dialog")}).describe(" | R57 |
| `get_cloud_session_transcript` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_cloud_session_transcript"),session_id:n().describe(" | R58 |
| `get_cloud_session` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_cloud_session"),session_id:n().describe(" | R58 |
| `get_context_usage` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_context_usage"),detail:B([" | R50 |
| `get_hooks_listing` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_hooks_listing")}).describe(" | R55 |
| `get_memory_dialog` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_memory_dialog")}).describe(" | R55 |
| `get_plan` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_plan")}).describe(" | R55 |
| `get_sandbox_dialog` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_sandbox_dialog"),lists:M().optional().describe(" | R55 |
| `get_session_cost` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_session_cost")}).describe(" | R50 |
| `get_settings` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_settings")}).describe(" | R48 |
| `get_skills_dialog` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_skills_dialog")}).describe(" | R55 |
| `get_status` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_status")}).describe(" | R55 |
| `get_task_output` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_task_output"),task_id:n().describe(" | R51 |
| `get_usage` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_usage"),skip_behaviors:M().optional().describe(" | R50 |
| `get_workspace_diff` | control-subtype | chunk-9p64a4yc.js: "subtype:x("get_workspace_diff"),uncommitted_hunks:M().optional().descri" | R58 |
| `hook_callback` | control-subtype | chunk-9p64a4yc.js: "subtype:x("hook_callback"),callback_id:n(),input:tDt(),tool_use_id" | R44 |
| `host_auth_token_refresh` | control-subtype | chunk-9p64a4yc.js: "subtype:x("host_auth_token_refresh"),status:ct([x(401),x(403)]).optional(),t" | R53 |
| `init_milestone` | control-subtype | chunk-c5fsrrt5.js: "subtype:"init_milestone",message:e" | R58 |
| `initialize` | control-subtype | chunk-9p64a4yc.js: "subtype:x("initialize"),hooks:Te(k3d(),P(Cn())).optional(),sdkM" | R41 |
| `interrupt` | control-subtype | chunk-9p64a4yc.js: "subtype:x("interrupt"),reason:n().optional().describe(" | R42 |
| `list_cloud_sessions` | control-subtype | chunk-9p64a4yc.js: "subtype:x("list_cloud_sessions"),user_initiated:M().optional().describe(" | R58 |
| `list_directory` | control-subtype | chunk-9p64a4yc.js: "subtype:x("list_directory"),path:n().describe('Directory to list, r" | R55 |
| `list_models` | control-subtype | chunk-9p64a4yc.js: "subtype:x("list_models")}).describe(" | R45 |
| `list_permission_rules` | control-subtype | chunk-9p64a4yc.js: "subtype:x("list_permission_rules")}).describe(" | R43 |
| `log_host_events` | control-subtype | chunk-9p64a4yc.js: "subtype:x("log_host_events"),host:u({session_id:n().describe(" | R55 |
| `mcp_authenticate` | control-subtype | chunk-reem340j.js: "request({subtype:"mcp_authenticate",serverName:e,redirectUri:s,re" | R46 |
| `mcp_call` | control-subtype | chunk-9p64a4yc.js: "subtype:x("mcp_call"),tool:n().describe(" | R46 |
| `mcp_clear_auth` | control-subtype | chunk-reem340j.js: "request({subtype:"mcp_clear_auth",serverName:e})).response}asyn" | R46 |
| `mcp_message` | control-subtype | chunk-9p64a4yc.js: "subtype:x("mcp_message"),server_name:n(),message:Ze()}).describe" | R47 |
| `mcp_oauth_callback_url` | control-subtype | chunk-reem340j.js: "request({subtype:"mcp_oauth_callback_url",serverName:e,callbackUrl:s}))" | R46 |
| `mcp_read_resource` | control-subtype | chunk-9p64a4yc.js: "subtype:x("mcp_read_resource"),serverName:n().describe(" | R46 |
| `mcp_reconnect` | control-subtype | chunk-9p64a4yc.js: "subtype:x("mcp_reconnect"),serverName:n()}).describe(" | R46 |
| `mcp_set_servers` | control-subtype | chunk-9p64a4yc.js: "subtype:x("mcp_set_servers"),servers:Te(n(),tSs()),hint:n().optional" | R47 |
| `mcp_status` | control-subtype | chunk-9p64a4yc.js: "subtype:x("mcp_status"),liveReply:M().optional().describe(" | R46 |
| `mcp_toggle` | control-subtype | chunk-9p64a4yc.js: "subtype:x("mcp_toggle"),serverName:n(),enabled:M()}).describe(" | R46 |
| `message_rated` | control-subtype | chunk-9p64a4yc.js: "subtype:x("message_rated"),messageUuid:n().describe(" | R59 |
| `oauth_token_refresh` | control-subtype | chunk-9p64a4yc.js: "subtype:x("oauth_token_refresh"),kind:x(" | R53 |
| `prompt_draft_activity` | control-subtype | chunk-9p64a4yc.js: "subtype:x("prompt_draft_activity")}).describe(" | R55 |
| `read_file` | control-subtype | chunk-9p64a4yc.js: "subtype:x("read_file"),path:n(),max_bytes:T().optional(),encod" | R55 |
| `register_device_hooks` | control-subtype | chunk-9p64a4yc.js: "subtype:x("register_device_hooks"),instance_id:n().regex(V).describe(" | R55 |
| `register_repo_root` | control-subtype | chunk-9p64a4yc.js: "subtype:x("register_repo_root"),directory:n(),reload_claude_md:M().opti" | R49 |
| `reload_connectors` | control-subtype | chunk-9p64a4yc.js: "subtype:x("reload_connectors")}).describe(" | R34 |
| `reload_output_styles` | control-subtype | chunk-9p64a4yc.js: "subtype:x("reload_output_styles")}).describe(" | R49 |
| `reload_plugins` | control-subtype | chunk-9p64a4yc.js: "subtype:x("reload_plugins"),hold_on_cache_impact:M().optional().des" | R49 |
| `reload_skills` | control-subtype | chunk-9p64a4yc.js: "subtype:x("reload_skills")}).describe(" | R49 |
| `remote_control_work_secret` | control-subtype | chunk-9p64a4yc.js: "subtype:x("remote_control_work_secret"),session_id:n().describe(" | R58 |
| `remote_control` | control-subtype | chunk-reem340j.js: "request({subtype:"remote_control",enabled:e,...s!==void 0&&{nam" | R58 |
| `remote_plumbing_call` | control-subtype | chunk-9p64a4yc.js: "subtype:x("remote_plumbing_call"),instance_id:n().regex(V).describe(" | R58 |
| `remote_tool_call` | control-subtype | chunk-9p64a4yc.js: "subtype:x("remote_tool_call"),instance_id:n().regex(V).describe(" | R58 |
| `remote_tools_announce` | control-subtype | chunk-9p64a4yc.js: "subtype:x("remote_tools_announce"),instance_id:n().regex(V).describe(" | R58 |
| `remote_tools_probe` | control-subtype | chunk-9p64a4yc.js: "subtype:x("remote_tools_probe"),instance_id:n().regex(V).describe(" | R58 |
| `remote_tools_reannounce` | control-subtype | chunk-9p64a4yc.js: "subtype:x("remote_tools_reannounce"),worker_epoch:T().int().min(1).describe(" | R58 |
| `rename_session` | control-subtype | chunk-9p64a4yc.js: "subtype:x("rename_session"),title:n(),source:B([" | R50 |
| `request_user_dialog` | control-subtype | chunk-9p64a4yc.js: "subtype:x("request_user_dialog"),dialog_kind:n().describe('Identifier fo" | R55 |
| `rewind_files` | control-subtype | chunk-9p64a4yc.js: "subtype:x("rewind_files"),user_message_id:n(),dry_run:M().optiona" | R50 |
| `seed_read_state` | control-subtype | chunk-9p64a4yc.js: "subtype:x("seed_read_state"),path:n(),mtime:T()}).describe(" | R50 |
| `select_chrome_browser` | control-subtype | chunk-9p64a4yc.js: "subtype:x("select_chrome_browser"),device_id:n().describe(" | R57 |
| `set_chrome_browser_hints` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_chrome_browser_hints"),preferredDeviceId:Qe().nullable().optio" | R57 |
| `set_color` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_color"),color:n()}).describe('Sets the session " | R55 |
| `set_cwd` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_cwd"),path:n().describe(" | R49 |
| `set_has_subscribers` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_has_subscribers"),has_subscribers:M().nullable().describe" | R55 |
| `set_hook_idle` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_hook_idle"),event:x(" | R55 |
| `set_host_prompt_open` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_host_prompt_open"),open:M()}).describe(" | R55 |
| `set_max_thinking_tokens` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_max_thinking_tokens"),max_thinking_tokens:T().int().nullable(" | R45 |
| `set_mcp_permission_mode_override` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_mcp_permission_mode_override"),serverName:n(),mode:eDt().nullable(),as" | R43 |
| `set_message_waiting` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_message_waiting"),waiting:M()}).describe(" | R55 |
| `set_model` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_model"),model:n().nullable().optional().describ" | R45 |
| `set_peer_delivery` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_peer_delivery"),shows_held_messages:M().optional().desc" | R55 |
| `set_permission_mode` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_permission_mode"),mode:eDt(),ultraplan:M().optional().des" | R43 |
| `set_proactivity_level` | control-subtype | chunk-apeq4vjx.js: "request:{subtype:"set_proactivity_level",level:e.proactivityLevel,offe" | R45 |
| `set_prompt_suggestions_paused` | control-subtype | chunk-9p64a4yc.js: "subtype:x("set_prompt_suggestions_paused"),paused:M()}).describe(" | R55 |
| `side_question` | control-subtype | chunk-7efwbsvy.js: "sendControlRequest({subtype:"side_question",question:h,history:U?.map(({q" | R50 |
| `start_shell_task` | control-subtype | chunk-9p64a4yc.js: "subtype:x("start_shell_task"),command:n().describe(" | R51 |
| `stop_task` | control-subtype | chunk-9p64a4yc.js: "subtype:x("stop_task"),task_id:n()}).describe(" | R51 |
| `submit_feedback` | control-subtype | chunk-9p64a4yc.js: "subtype:x("submit_feedback"),description:n(),surface:B([" | R59 |
| `submit_survey_feedback` | control-subtype | chunk-9p64a4yc.js: "subtype:x("submit_survey_feedback"),description:n().describe(" | R59 |
| `success` | control-subtype | chunk-9p64a4yc.js: "subtype:x("success"),request_id:n().describe(" | R40 |
| `turn_handoff` | control-subtype | chunk-9p64a4yc.js: "subtype:x("turn_handoff"),messages:P(ct([zRi(),KRi()])).min(1).ma" | R55 |
| `ui_attach` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_attach"),surface:O(),client_id:q(),viewport:zs()" | R56 |
| `ui_client_fault` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_client_fault"),phase:B([" | R56 |
| `ui_client_module` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_client_module"),plugin:n().describe(" | R56 |
| `ui_client_press` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_client_press"),element:n().max(H).describe(" | R56 |
| `ui_close` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_close"),id:G6t().describe(" | R56 |
| `ui_copy` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_copy"),surface:O(),client_id:q(),plugin:n().de" | R56 |
| `ui_detach` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_detach"),client_id:q()}).describe(" | R56 |
| `ui_focus` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_focus"),component:Cs(),instance_id:n().max(H),i" | R56 |
| `ui_input` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_input"),plugin:n().max(H).describe(" | R56 |
| `ui_message` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_message"),surface:O().optional().describe(" | R56 |
| `ui_pane_focus` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_pane_focus"),id:G6t().nullable().describe(" | R56 |
| `ui_pane_show` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_pane_show"),id:G6t().describe(" | R56 |
| `ui_panes` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_panes"),client_id:q().optional()}).describe(" | R56 |
| `ui_press` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_press"),plugin:n().describe(" | R56 |
| `ui_prompt_autocomplete` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_prompt_autocomplete"),text:n().max(se).describe(" | R56 |
| `ui_prompt_edit` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_prompt_edit"),text:n().max(se).describe(" | R56 |
| `ui_prompt_fill` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_prompt_fill"),surface:O(),client_id:q(),text:n().max(" | R56 |
| `ui_prompt_paint` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_prompt_paint"),surface:O(),client_id:q(),layer:n().des" | R56 |
| `ui_prompt_read` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_prompt_read"),surface:O(),client_id:q()}).describe(" | R56 |
| `ui_prompt_suggest` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_prompt_suggest"),surface:O(),client_id:q(),text:n().max(" | R56 |
| `ui_read_selection` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_read_selection"),surface:O(),client_id:q()}).describe(" | R56 |
| `ui_render` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_render"),surface:O().describe(" | R56 |
| `ui_scroll` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_scroll"),component:Cs(),instance_id:n().max(H),o" | R56 |
| `ui_select` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_select"),plugin:n().max(H).describe(" | R56 |
| `ui_view` | control-subtype | chunk-9p64a4yc.js: "subtype:x("ui_view"),surface:O(),client_id:q(),plugin:n().de" | R56 |
| `ultrareview_launch` | control-subtype | chunk-reem340j.js: "request({subtype:"ultrareview_launch",args:e,confirm:s?.confirm??!1" | R58 |
| `update_cloud_session` | control-subtype | chunk-9p64a4yc.js: "subtype:x("update_cloud_session"),session_id:n().describe(" | R58 |
| `update_queued_message` | control-subtype | chunk-reem340j.js: "request({subtype:"update_queued_message",message_uuid:e,...s});return " | R50 |
| `update_settings` | control-subtype | chunk-9p64a4yc.js: "subtype:x("update_settings"),source:B([" | R48 |
| `upload_device_hook_template` | control-subtype | chunk-9p64a4yc.js: "subtype:x("upload_device_hook_template"),template:n().regex(V).describe(" | R55 |
| `.mcp.json` | other | chunk-w5hzhzjk.js: "List of approved MCP servers from .mcp.json" | R4 |
| `anthropic/alwaysLoad` | other | chunk-mekvcn1j.js: "alwaysLoad:"anthropic/alwaysLoad"" | R17 |
| `anthropic/maxResultSizeChars` | other | chunk-mekvcn1j.js: "maxResultSizeChars:"anthropic/maxResultSizeChars"" | R16 |
| `anthropic/requiresUserInteraction` | other | chunk-mekvcn1j.js: "requiresUserInteraction:"anthropic/requiresUserInteraction"" | R17 |
| `anthropic/searchHint` | other | chunk-mekvcn1j.js: "searchHint:"anthropic/searchHint"" | R17 |
| `control_cancel_request` | other | chunk-9p64a4yc.js: "type:x("control_cancel_request"),request_id:n().describe(" | R40 |
| `control_request` | other | chunk-068a3sg1.js: "type:x("control_request"),request_id:n()" | R40 |
| `control_response` | other | chunk-9p64a4yc.js: "type:x("control_response")" | R40 |
| `io.modelcontextprotocol/skills` | other | chunk-pnr7bygn.js: "var Mlr="io.modelcontextprotocol/skills"" | R61 |
| `managed-mcp.json` | other | chunk-w5hzhzjk.js: "claude.ai cloud MCP connectors load alongside managed-mcp.json" | R31 |
| `mcp-needs-auth-cache.json` | other | chunk-bdv9drsv.js: ""mcp-needs-auth-cache.json"" | R22 |
| `mcp__` | other | chunk-1mh7cgwz.js: "mcp__${e}__${n}" | R17 |

## Completeness

Searched on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec. Every count equals the root spec's count of 2026-12-18.

- `option`: 124 registrations and 121 option-class lines. F11 takes 8 root options (`--mcp-config`, `--strict-mcp-config`, `--channels`, `--dangerously-load-development-channels`, `--await-initialize`, `--initialize-fields`, `--sdk-url`, `--await-claim`) and 26 options of the `mcp` subcommands. `mcp xaa setup --issuer` and `mcp xaa setup --client-id` are `.requiredOption(` registrations, which the option search does not return; they were found by reading `chunk-4nc4k4gj.js`. The `--mcp-config` and `--strict-mcp-config` registrations in `chunk-sk23fbq3.js` are options of the agent view's dispatched sessions and are left to F12. `--permission-prompt-tool` is F08's.
- `subcommand`: 77 registrations. F11 takes `mcp` and its 15 subcommands, `mcp xaa` and its four included (the tree read in `chunk-4nc4k4gj.js`, function `ue`).
- `slash-command`: 101 names. F11 takes `/mcp`. `/mcp__` (a server's prompts as commands) is F03's.
- `keybinding-action`: 178 strings. None is F11's; they are F02's.
- `setting-key`: 237 members. F11 takes 14. `allowManagedMcpServersOnly` is F09's (f09/R30). The members `mcpServers` and `channels` of the plugin descriptor are F10's; `allowClaudeInChromeWithManagedMcp` and `remoteTools` are left to F14.
- `env-var`: 1427 registry names and 390 `process.env` names (1547 distinct). F11 takes 52, chosen by the reading of spec D10: the names holding `MCP`, `SDK`, `ENTRYPOINT` or `XAA` were read one by one.
- `hook-event`: 35 names. None is F11's; `Elicitation` and `ElicitationResult` are F10's.
- `tool`: 52 files and 93 definitions. F11 takes 5: ListMcpResourcesTool, ReadMcpResourceTool and ReadMcpResourceDirTool (`chunk-rk6sjbvx.js`), RefreshMcpTools and ReadWidgetContext (`chunk-706v46py.js`). Their names were read from `chunk-1e5xszve.js`, `chunk-f7sg730e.js`, `chunk-f0r5c60f.js` and `chunk-apeq4vjx.js`. The background MCP task tools are F12's, and the connector directory tools (list, search and resolve the vendor's connectors) are F14's.
- `tool-input-key`: read from the input schema of each F11 tool in the chunk that defines it: 7 keys of 5 tools. No fixture records the `toolDefinitions` of these tools, so there was nothing to cross-check.
- `message-subtype`: 83 and 5 (87 items). None is F11's; they are F01's.
- `control-subtype`: 111 and 177; 90 of the 177 remain after removing the 87 message-subtype names, and the union with the 111 is 127 names. F11 takes all 127, and `success` (a `control_response` subtype that the removal took out, spec D1): 128 items.
- `other`: the three control envelope types, the three file names the MCP client reads or writes, and the `mcp__` prefix of a server's tool names, read in the chunks named in their rows.

Added on 2027-01-01 for 2.1.358 (product-parity/D50), from the changelog entries after 2.1.337, the strings of the executable and the tool types:

- New items: `McpEvents` with its six input keys, `disableMcpEvents`, `CLAUDE_CODE_EXPERIMENTAL_MCP_EVENTS`, `CLAUDE_CODE_MCP_START_AFTER_RESUME_LOAD`, `CLAUDE_CODE_SDK_HAS_QUIET_SESSIONS_ASK` and an option of `mcp list` whose flag the strings do not show. Ticket 59 records the flag and writes it here. The tool `read_app_message` with its one key reads what an MCP App sent, as its `widget_id` and its answer say, so it stands beside ReadWidgetContext under R35.
- Gone with XAA in 2.1.352 (R24, withdrawn): `mcp xaa` with its commands and options, `mcp add --xaa`, `xaaIdp`, `CLAUDE_CODE_ENABLE_XAA` and `MCP_XAA_IDP_CLIENT_SECRET`. Their rows stay.
- Five names of 2.1.337 that no row had: the four `_meta` members of a tool and the skills extension.
- `CLAUDE_CODE_MCP_TASK_ROUND_BACKGROUND_MS`, new in 2.1.358, belongs to the background tasks of F12. The names `CLAUDE_CODE_MCP_SERVE_*` (ten in 2.1.337 and `CLAUDE_CODE_MCP_SERVE_START_REPOS`, new) are no members of the variable registry and were not read one by one. `CLAUDE_CODE_MCP_SKIP_UNCHANGED_RELIST` stands in two lists of names of 2.1.337 and has no reader there.
- The control subtypes of 2.1.358 cannot be listed from its strings, so a new one is not noticed until a run shows it.

Not reached:

- Env-var names without one of the four words, whose effect may be F11's (for example `CLAUDE_CODE_MESSAGING_SOCKET` or `AI_AGENT`, which a `headersHelper` receives), were not read one by one. The four words select 86 names; besides the 52 of F11, 34 were read and left to other families:
  - already listed by another family: `DEBUG_SDK` (F01), `CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH`, `CLAUDE_CODE_SDK_HAS_OAUTH_REFRESH` and the four `CLOUDSDK_*` names (F04), `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING` and `CLAUDE_CODE_WEBFETCH_MCP_TOOL` (F08);
  - plugins' servers (F10): `CLAUDE_CODE_PLUGIN_MCPB_DIR`, `CLAUDE_CODE_PLUGIN_REMOTE_MCP_REACHABLE_HOSTS_HINT`, `CLAUDE_CODE_SKIP_PLUGIN_LOCAL_MCP_SERVERS`, `CLAUDE_CODE_SKIP_PLUGIN_MCP_BUNDLES`, `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS`, `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS_EXCEPT` and `CLAUDE_CODE_SYNC_PLUGINS_MCP_TIMEOUT_MS`;
  - background and delegated work (F12): `CLAUDE_CODE_DISABLE_MCP_TASKS`, `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND`, `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`, `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` and `CLAUDE_BG_DISPATCH_ENTRYPOINT`;
  - hosted and remote capabilities (F14): `CLAUDE_CODE_BRIDGE_MCP_CARRIER`, `CLAUDE_CODE_BRIDGE_CHILD_CLI_ENTRYPOINT`, `CLAUDE_CODE_BRIDGE_CHILD_PROJECTS_ENTRYPOINT`, `CLAUDE_CODE_CHROME_LATE_MCP_SERVER`, `CLAUDE_CODE_CHROME_MCP_ORG_DENIED`, `CLAUDE_CODE_HOST_GUARDS_ARTIFACTS_MCP`, `CLAUDE_CODE_REMOTE_MCP_CONFIG`, `CLAUDE_CODE_REMOTE_SDK_URL`, `CLAUDE_CODE_REMOTE_TOOLS_MCP_ONLY`, `CLAUDE_CODE_SDK_HAS_SESSIONS_OAUTH_REFRESH` and `CLAUDE_CODE_SPARE_DEFER_ALL_MCP`;
  - no protocol of this family: `ANDROID_SDK_ROOT` and `SDK_NATIVE_BIN`.
- The body of each control subtype was not read field by field; the rows name each request's purpose from its schema's description.
- The MCP client library's own request set (`chunk-5mcbtv1b.js`, `chunk-841v65wt.js`) beyond the methods the rows name, the `/mcp` panel's full menu and the wording of `mcp list` were not listed as items.
- The `type` values of the server schema (`stdio`, `sse`, `http`, `streamable-http`, `ws`, `sdk`, `claudeai-proxy`, `sse-ide`, `ws-ide`) are not items of any kind; R6 to R9, R34 and R47 own them, and the IDE types are F13's.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 15 rows here (15 `env-var`) under R34, R39, R54. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
