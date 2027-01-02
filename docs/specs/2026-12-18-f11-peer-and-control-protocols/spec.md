---
title: "F11 Peer and control protocols: MCP clients and servers, the stream-json control protocol and programmatic clients"
spec_id: f11-peer-and-control-protocols
status: in-progress
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:add57157d6438b18b4b34ac9dfd9753817f4cb49b9cf5467256c10f14e3d5f61"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F11 Peer and control protocols: MCP clients and servers, the stream-json control protocol and programmatic clients

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F11: the MCP client (its configuration, scopes, transports, sign-in, tools and resources), the `mcp` subcommands and the `/mcp` panel, the MCP server that `mcp serve` starts, and the stream-json control protocol with every control subtype that a programmatic client or a host sends or answers. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a client or peer author, I can negotiate capabilities, correlate requests and cancel work over the public protocol." Its distinguishing observation: "Compare records in each direction with a controlled peer, including malformed input and disconnect. No uncorrelated result or implicit grant. Internal events are not the public schema."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic". The MCP and control protocols are public schemas that programs parse, so they are copied key for key, and only values that name the product change (ADR 0037).

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register parts.

## Goals, non-goals, anti-goals

- Goal: every F11 item the extraction method of the root spec returns is owned by one row here, the 128 control subtypes included.
- Goal: the control subtypes that only a host of the vendor uses (its desktop app, its cloud sessions, its plugin surfaces, its browser extension) are told apart from the ones a script author uses, so that the first release builds the second group and defers the first.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the stream-json record shapes, the message subtypes and the top-level records other than the control envelopes. F01 owns them (f01/R20 to f01/R44).
- Anti-goal: an uncorrelated reply, or a grant that a peer or a client gets without a decision. A control reply carries the `request_id` it answers, and a tool server's text never grants permission (product-parity, "Data, recovery and trust").

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | `--mcp-config` loads tool servers from JSON files or JSON strings, several at once, and checks each entry against the server schema before any server starts. | chunk-ht86dyvc.js: ".option("--mcp-config <configs...>","Load MCP servers from JSON files or strings"; research/register.md, the MCP client lifecycle row | in |
| **R2** | `--strict-mcp-config` starts only the command line's servers and ignores every other source. | chunk-ht86dyvc.js: ".option("--strict-mcp-config","Only use MCP servers from --mcp-config, ignoring all other"; research/register.md, the `--strict-mcp-config` rows | in |
| **R3** | Servers saved in the user, project and local scopes start as recorded: one declaration per name (local over project over user, the command line over all), listed in scope order. | chunk-4nc4k4gj.js: "Configuration scope (local, user, or project)"; research/register.md, "Tool server scopes and permissions" | in |
| **R4** | The shell asks once about each new `.mcp.json` server of a trusted workspace, and `enableAllProjectMcpServers`, `enabledMcpjsonServers` and `disabledMcpjsonServers` record or skip the answer. | chunk-w5hzhzjk.js: "enableAllProjectMcpServers:()=>M().optional().describe("Whether to automatically approve all MCP servers in the project"; research/register.md, the project server rows | in |
| **R5** | Print mode in a workspace that was never trusted starts no `.mcp.json` server and prints one notice with the trust remedy; user, local and command-line servers start. | chunk-w5hzhzjk.js: "List of approved MCP servers from .mcp.json"; research/interaction-contract.md, "Tool servers, agent files and permission rules" | in; Deviates: ADR 0052 |
| **R6** | A stdio server is started with the recorded environment, probed with `server/discover`, initialized with the client's capabilities, listed and called; a non-JSON line is skipped, a malformed tool is left out alone, and the process is closed at exit. | chunk-w5hzhzjk.js: "type:x("stdio").optional(),command:n().min(1"; research/register.md, the MCP client lifecycle and faults rows | in; Deviates: ADR 0046 |
| **R7** | A Streamable HTTP server (`http`, alias `streamable-http`) is spoken to with sessions, event-stream answers, a replayed call after an expired session, and the recorded handling of 403, 404, 500 and malformed answers. | chunk-w5hzhzjk.js: "J5n=f(()=>u({type:B(["http","streamable-http"]).transform(()=>"http"),ur"; research/register.md, the Streamable HTTP rows | in; Deviates: ADR 0050 |
| **R8** | A legacy SSE server (`sse`) receives the `endpoint` event on `GET /sse` and its requests by `POST`. | chunk-w5hzhzjk.js: "type:x("sse"),url:lt(),headers:Te(n(),n()).optional()"; research/register.md, the legacy SSE transport row | in |
| **R9** | A WebSocket server (`ws`) is spoken to over one socket. | chunk-w5hzhzjk.js: "type:x("ws"),url:lt(),headers:Te(n(),n()).optional()" | in |
| **R10** | A remote server's `headers` expand `${VAR}` and `${VAR:-default}`, and a `headersHelper` script adds headers with the recorded environment. | chunk-w5hzhzjk.js: "url:lt(),headers:Te(n(),n()).optional(),headersHelper:n().optional(),oauth:gr().optional(),timeout:Oe().opti"; research/register.md, the headers and `headersHelper` row | in; Deviates: ADR 0050 |
| **R11** | MCP HTTP and SSE connections follow `HTTP_PROXY` and `NO_PROXY`, and a proxy's 403 to `CONNECT` or 407 is handled as recorded. | chunk-19h2agpx.js: "HTTP_PROXY (upper or lower case), or add the hook's host to NO_PROXY."; research/register.md, the proxy rows | in |
| **R12** | Connecting, waiting and calling follow the timeout, batch, wait-before-input, retry and discovery-cache variables, and a refused connection is retried on the recorded schedule. | chunk-gw03y702.js: "MCP_TIMEOUT:()=>Cbl"; research/register.md, the HTTP connection refusal retries row | in |
| **R13** | A server's `notifications/tools/list_changed` makes the client list the tools again, also during a call, during the first listing and when the server did not declare that its list changes. | chunk-5mcbtv1b.js: "method:Yn("notifications/tools/list_changed"),params:s.optional("; changelog 2.1.346: "when the server doesn't declare `tools.listChanged`"; research/register.md, the list_changed rows | in |
| **R14** | A server's `roots/list` request is answered with the workspace root. | chunk-841v65wt.js: "listRoots(){return{method:"roots/list"}}"; research/register.md, the `roots/list` row | in |
| **R15** | A server's `elicitation/create` (form or URL mode) is put to the user, or to a programmatic client as the `elicitation` control request, and the answer goes back to the server. | chunk-5mcbtv1b.js: "se=o.extend({method:Yn("elicitation/create"),params:ae})"; chunk-9p64a4yc.js: "subtype:x("elicitation"),mcp_server_name:n(),message:n(),mode:B(" | in |
| **R16** | A large tool result is saved to a file with a preview within the output-token limit or the limit that its tool names, and the pictures of a result, a failed one too, are saved, named and sent, as recorded. | chunk-gw03y702.js: "MAX_MCP_OUTPUT_TOKENS:()=>uM"; changelog 2.1.339: "Claude not seeing images in failed MCP tool results"; research/register.md, the large and image result rows | in; Deviates: ADR 0095 |
| **R17** | A server's tools are offered as `mcp__<server>__<tool>`, deferred behind tool search or offered directly when tool search is off, with the description length cap, the discovery variables, and the marks by which an entry or a tool asks to be always offered, to be found by a hint or to be approved by a person. | chunk-1mh7cgwz.js: "mcp__${e}__${n}"; chunk-mekvcn1j.js: "alwaysLoad:"anthropic/alwaysLoad""; research/register.md, the deferred tools and tool search rows | in |
| **R18** | Escape during a slow MCP call cancels it with `notifications/cancelled` before the next prompt. | chunk-5mcbtv1b.js: "PGr=i.extend({method:Yn("notifications/cancelled"),params:D})"; research/register.md, the Escape during a slow call row | in |
| **R19** | ListMcpResourcesTool, ReadMcpResourceTool and ReadMcpResourceDirTool list and read a server's resources, save a binary blob to a file, and list a directory resource. | chunk-rk6sjbvx.js: "aliases:["ListMcpResources"],searchHint:"list resources from connected MCP servers"; research/register.md, the tools, prompts and resources row | in |
| **R20** | RefreshMcpTools, when its variable turns it on, lists the tools of one or every connected server again and reports what changed. | chunk-706v46py.js: "name:XL,searchHint:"refresh or re-sync tool lists from connected MCP servers" | in |
| **R21** | `/mcp` lists the servers by scope with their state and opens a server's details with Reconnect, Enable or Disable, Authenticate, Re-authenticate and Clear authentication; it also lists the project's servers that wait for an approval or were rejected, with what to do; `/mcp reconnect`, `/mcp enable` and `/mcp disable` take a server or `all`. | chunk-apeq4vjx.js: "type:"local-jsx",name:"mcp",description:"Manage MCP servers",immediate:!0"; changelog 2.1.352: "pending approval or were rejected, with what to do about each"; research/register.md, the `/mcp` panel rows | in |
| **R22** | A remote server that answers 401 is signed in to, from the shell or by the Model's two sign-in tools: protected-resource discovery, client registration, the browser callback, the token exchange and refresh, with the state kept per server. | chunk-841v65wt.js: "let s=await Ih(e,"oauth-protected-resource",r,{protocolVersion:t?.protoc"; research/register.md, the authentication discovery and Authenticate rows | in; Deviates: ADR 0050 |
| **R23** | `mcp login <name>` (with `--no-browser`) signs in to a server from the command line, and `mcp logout <name>` clears its stored sign-in. | chunk-4nc4k4gj.js: ".command("login <name>").description("Authenticate with an MCP server" | in |
| **R24** | With XAA turned on, `mcp xaa setup`, `login`, `show` and `clear` manage an identity provider connection, and `mcp add --xaa` makes a server sign in through it. | chunk-4nc4k4gj.js: ".command("xaa").description("Manage the XAA (SEP-990) IdP connection")"; changelog 2.1.352: "Removed the experimental `CLAUDE_CODE_ENABLE_XAA` sign-in for MCP servers" | Withdrawn (2027-01-01: not-copied: not applicable, product-parity/D50) |
| **R25** | `mcp add` writes a stdio, SSE or HTTP server to a scope, with its environment, headers and sign-in client settings. | chunk-4nc4k4gj.js: ".command("add <name> <commandOrUrl> [args...]").summary("Add an MCP server")"; research/register.md, the `mcp add` rows | in |
| **R26** | `mcp add-json` adds a server from a JSON string, or from stdin with `-`, to a scope. | chunk-4nc4k4gj.js: ".command("add-json <name> <json>").description("Add an MCP server" | in |
| **R27** | `mcp list` checks and lists every configured server with its state, and `mcp get <name>` prints one server's details; `.mcp.json` servers waiting for approval are shown as pending and not connected, and a secret header or environment value reads `[REDACTED]`. | chunk-4nc4k4gj.js: ".command("list").description("List configured MCP servers."; changelog 2.1.346: "hide secret header and environment values, such as `Authorization` tokens"; research/register.md, the `mcp add`, `list`, `get` and `remove` rows | in |
| **R28** | `mcp remove <name>` removes a server from the scope `-s` names, or from the one scope that holds it. | chunk-4nc4k4gj.js: ".command("remove <name>").description("Remove an MCP server")" | in |
| **R29** | `mcp reset-project-choices` forgets every approval and rejection of the project's `.mcp.json` servers. | chunk-4nc4k4gj.js: ".command("reset-project-choices").description("Reset all approved and rejected project-scoped" | in |
| **R30** | `mcp add-from-claude-desktop` imports the servers of the desktop app's configuration on Mac and WSL. | chunk-4nc4k4gj.js: ".command("add-from-claude-desktop").description("Import MCP servers from Claude Desktop" | deferred: further platforms phase |
| **R31** | Managed policy decides which servers may run: `allowedMcpServers`, `deniedMcpServers`, `managedMcpServers` and `managed-mcp.json`, `disableLocalMcpServers`, `disableDirectMcpSkills` and the allowlist variable. | chunk-w5hzhzjk.js: "allowedMcpServers:()=>fe(()=>P(iUi())).describe("Enterprise allowlist of the MCP servers users may use. Governs servers" | in |
| **R32** | `desktopMcpServersListScope` decides where the allow and deny lists apply to servers added in the desktop app (ADR 0076). | chunk-w5hzhzjk.js: "desktopMcpServersListScope:()=>n().optional().catch("all"" | deferred: server and web-app phase |
| **R33** | Channels: servers named by `--channels` (or loaded for development) push inbound messages into the Session, as `channelsEnabled`, `allowedChannelPlugins` and the `channel_enable` request allow; the reference runs them only when the vendor's flag `tengu_harbor` and its organisation policy allow it. | chunk-ht86dyvc.js: "new wi("--channels <servers...>","MCP servers whose channel notifications (inbound push)"; chunk-3j6a2jhb.js: "function L1t(){if(!S("tengu_harbor",!1))return!0;" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46) |
| **R34** | The vendor's hosted connectors: `mcp add --web`, the `claudeai-proxy` servers, their variables and settings, and `reload_connectors` (ADR 0076). | chunk-4nc4k4gj.js: "new wi("--web","Add the server to claude.ai as a connector" | deferred: server and web-app phase |
| **R35** | MCP Apps: views a server shows in a host, and ReadWidgetContext, which reads what a view shared (ADR 0076). | chunk-706v46py.js: "name:iIn,searchHint:"read the state an MCP App view shared" | deferred: server and web-app phase |
| **R36** | `mcp serve` runs an MCP server over stdio, in a folder that is not trusted without that folder's hooks: `initialize` echoes the requested protocol version, the tool list offers the built-in tools, and a tool call runs one without an allow rule; a deny rule stops a call, and WebSearch needs an allow rule (D23). | chunk-4nc4k4gj.js: ".command("serve").description("Start the Claude Code MCP server"; research/register.md, the `mcp serve` over stdio row | in; Deviates: ADR 0037, ADR 0112 |
| **R37** | `mcp serve --transport http --port` serves the same over HTTP on loopback, and `--result-format` returns raw or rendered tool results. | chunk-4nc4k4gj.js: "new wi("--transport <transport>","Transport for MCP JSON-RPC").choices(["stdio","http"])" | Withdrawn (2027-01-01: not-copied: not applicable, product-parity/D46) |
| **R38** | `mcp serve --session-tunnel` relays tool calls through the vendor's session tunnel (ADR 0076). | chunk-4nc4k4gj.js: ".option("--session-tunnel","With --transport http --port 28471: dial the session tunnel" | Withdrawn (2027-01-01: not-copied: not applicable, product-parity/D46) |
| **R39** | Internal switches of the MCP client with no behaviour a user or a script can observe: the client library generation, a Linux memory cgroup, a hosted worker's diagnostics, an internal computer-use server, two variables that only the Agent SDK's client code reads, and the debug log switch. | chunk-gw03y702.js: "MCP_SDK_GENERATION:()=>ml" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R40** | Control messages on stdin and stdout: every `control_request` gets one `control_response` (`success` or `error`) with its `request_id`, an unknown subtype is refused with `unsupported_request`, and `control_cancel_request` withdraws a pending request. | chunk-9p64a4yc.js: "type:x("control_cancel_request"),request_id:n().describe("; research/register.md, the control requests row | in |
| **R41** | `initialize` registers the client's hooks, SDK servers, agents and output schema and answers with the commands, Models and account; `--await-initialize` and `--initialize-fields` read it at start-up. | chunk-9p64a4yc.js: "subtype:x("initialize"),hooks:Te(k3d(),P(Cn())).optional(),sdkM"; research/register.md, the control requests row | in |
| **R42** | `interrupt` stops the running Turn, idle or during a stream, names the queued messages or cancels them, and the run goes on with the next user record. | chunk-9p64a4yc.js: "subtype:x("interrupt"),reason:n().optional().describe(" | in |
| **R43** | The client answers permission questions (`can_use_tool`), sets the permission mode, lists the live rules, and overrides a server's tool permissions; a reply with an unknown `request_id` is ignored. | chunk-9p64a4yc.js: "subtype:x("can_use_tool"),tool_name:n(),mcp_server:aKn().optional"; research/register.md, the control requests row | in |
| **R44** | Hooks that the client registered at `initialize` are called back with `hook_callback`, and their answer is used as a hook's output. | chunk-9p64a4yc.js: "subtype:x("hook_callback"),callback_id:n(),input:tDt(),tool_use_id" | in |
| **R45** | The client changes the Model, the thinking budget and the proactivity level of the Session and lists the Models it may select. | chunk-9p64a4yc.js: "subtype:x("set_model"),model:n().nullable().optional().describ" | in |
| **R46** | The client reads the servers' state, reconnects, turns on or off, calls a tool, reads a resource, and runs or clears a server's sign-in over the control protocol. | chunk-9p64a4yc.js: "subtype:x("mcp_status"),liveReply:M().optional().describe(" | in |
| **R47** | Servers that the client hosts in its own process (`sdk` servers) exchange MCP messages through `mcp_message`, and `mcp_set_servers` replaces the set during the run. | chunk-9p64a4yc.js: "subtype:x("mcp_message"),server_name:n(),message:Ze()}).describe" | in |
| **R48** | The client reads the effective and per-source settings, applies flag settings, and writes the local or user settings file. | chunk-9p64a4yc.js: "subtype:x("apply_flag_settings"),settings:Te(n(),ce())}).describe(" | in |
| **R49** | The client reloads plugins, skills and output styles, adds a working root, and changes the working folder. | chunk-9p64a4yc.js: "subtype:x("register_repo_root"),directory:n(),reload_claude_md:M().opti" | in |
| **R50** | The client renames the Session or asks for a title, rewinds files, seeds the read state, asks a side question, asks for file suggestions, context use, cost and usage, edits or drops a queued message, and ends the Session. | chunk-9p64a4yc.js: "subtype:x("rewind_files"),user_message_id:n(),dry_run:M().optiona" | in |
| **R51** | The client stops a task, reads its output, sends running work to the background, and starts a shell task. | chunk-9p64a4yc.js: "subtype:x("stop_task"),task_id:n()}).describe(" | in |
| **R52** | The client signs the run in to a Claude account through `claude_authenticate` and its callback and completion requests; a sign-in to the vendor's Console is refused. | chunk-reem340j.js: "request({subtype:"claude_authenticate",loginWithClaudeAi:e,consolePr" | in; Deviates: ADR 0014, ADR 0104 |
| **R53** | The CLI asks a host for a fresh credential that the host manages (`oauth_token_refresh`, `host_auth_token_refresh`) (ADR 0076). | chunk-9p64a4yc.js: "subtype:x("host_auth_token_refresh"),status:ct([x(401),x(403)]).optional(),t" | deferred: server and web-app phase |
| **R54** | A programmatic client names itself: the entrypoint, the SDK version and the client application reach the headers of a request with an Anthropic API key, and two variables ask for extra Session state and start-up records. | chunk-gw03y702.js: "CLAUDE_AGENT_SDK_CLIENT_APP:()=>Mc" | in |
| **R55** | Requests that a host's own interface sends: its dialogs drawn with its own widgets, typing and waiting states, held peer messages, pre-warmed spares, device hooks and turn handoff (ADR 0076). | chunk-9p64a4yc.js: "subtype:x("get_status")}).describe("; chunk-ht86dyvc.js: "new wi("--await-claim","Start as a pre-warmed spare for an SDK host" | deferred: server and web-app phase |
| **R56** | The plugin UI surface requests (`ui_*`) that a host's surface sends to draw, focus and drive a plugin's panes and composer (ADR 0076). | chunk-9p64a4yc.js: "subtype:x("ui_attach"),surface:O(),client_id:q(),viewport:zs()" | deferred: server and web-app phase |
| **R57** | Browser extension and voice requests: the connected browsers, their dialog, the browser choice, and dictation (ADR 0076). | chunk-9p64a4yc.js: "subtype:x("get_chrome_browsers")}).describe(" | deferred: server and web-app phase |
| **R58** | Cloud and remote requests: cloud Sessions and their transcripts, Remote Control, remote tools, hosted review, the remote container's version and diff, and the remote WebSocket transport of `--sdk-url` (ADR 0076). | chunk-ht86dyvc.js: "new wi("--sdk-url <url>","Use remote WebSocket endpoint for SDK I/O streaming"; chunk-9p64a4yc.js: "subtype:x("list_cloud_sessions"),user_initiated:M().optional().describe(" | deferred: server and web-app phase |
| **R59** | Feedback, survey answers and message ratings sent to the vendor through the control protocol. | chunk-9p64a4yc.js: "subtype:x("submit_feedback"),description:n(),surface:B([" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0038) |
| **R60** | When a tool server refuses a call because nobody is signed in and no refresh mends it, or because the sign-in lacks a scope, the shell asks whether to sign in now and makes the call once more after the sign-in. | changelog 2.1.349: "Added a sign-in prompt when an MCP server"; chunk-bh762e2f.js: "needs additional permissions for this tool (it asked for the scope" | in |
| **R61** | Skills that a connected tool server offers are listed for the Model and in the `/` menu and loaded from the server, with every Provider, unless managed `disableDirectMcpSkills` turns them off. | changelog 2.1.353: "Skills from MCP servers are now generally available"; chunk-pnr7bygn.js: "var Mlr="io.modelcontextprotocol/skills"" | in |
| **R62** | McpEvents, when its variable turns it on, lists the event types that connected tool servers offer and subscribes to one after the user approved it; managed `disableMcpEvents` turns it off. | changelog 2.1.349: "Added subscribing to events from MCP servers (opt-in beta" | deferred: after the first release |

Acceptance examples:

- R1: Given `--mcp-config` with one file and one JSON string, when print mode runs, then both servers start and appear in `system/init`, as the reference does; an entry that fails the schema is reported before any server starts.
- R5: Given a workspace that was never trusted with one `.mcp.json` server, when `ryuzi -p` runs, then the server's command never starts, stderr holds one notice in the form of ADR 0052, and the reply and exit status are those of a run without the server.
- R13: Given a stdio server that declared `tools.listChanged`, when it sends `notifications/tools/list_changed` during a call, then the client lists the tools again and the next request offers the new tools (`tests/fixtures/protocols/mcp-stdio-list-changed-print.json`).
- R60: Given a call that a tool server answers with 401 and no stored sign-in, when the user chooses to sign in and finishes in the browser, then the call is made exactly once more; on a no the call fails and the server's other tools still work.
- R61: Given a connected tool server that offers a skill, when a request goes to any Provider, then the skill stands in its skill list, and a call of the Skill tool loads the text from that server.
- R36: Given `ryuzi mcp serve` over stdio, when a client sends `initialize` with protocol version `2025-11-25`, then the answer echoes that version and names Ryuzi, as `tests/fixtures/protocols/mcp-serve-stdio.json` records with the substitutions of ADR 0037.
- R36: Given the deny rule `Bash` in the user's settings, when a client of `ryuzi mcp serve` calls Bash, then no command runs and the answer is a result with `isError` true (ADR 0112).
- R40: Given `-p --input-format stream-json --output-format stream-json --verbose`, when a client writes a `control_request` with an unknown subtype, then exactly one `control_response` of subtype `error` with `error_code` `unsupported_request` and the same `request_id` is written (`tests/fixtures/protocols/stream-json-control-requests.json`).
- R42: Given a Turn whose reply is held mid-stream, when the client writes `interrupt`, then the Turn ends once, the `control_response` names the request, and the next user record starts a new Turn.
- R43: Given `--permission-prompt-tool stdio`, when the Model asks for a Write, then the client receives `can_use_tool`; a reply with an unknown `request_id` changes nothing, and the right reply decides the Action.

Notes on the rows:

- The stream-json records that this family's behaviour writes (`system/init`'s `mcp_servers`, `system/elicitation_complete`, `system/control_request_progress`, `system/session_state_changed` and the others) are F01's shapes (f01/R28, f01/R37, f01/R38). R40 owns only the control envelopes.
- `update_environment_variables`, which a host writes to stdin, is F01's item (f01/R44). The reference takes only its own sign-in tokens from it, so the credential part belongs to R53, and the answer to the line to R40.
- `--permission-prompt-tool` and the permission prompts of tool-server tools are F08's (permission prompts); R43 owns the `can_use_tool` exchange over the control protocol. Whole-server permission rules (ADR 0064) are F09's permission rules, and `allowManagedMcpServersOnly` is f09/R30.
- A server's prompts offered as `/mcp__<server>__<prompt>` commands are F03's (the command registry). The hook events of elicitation are F10's, and a plugin's own servers (its `mcpServers` and `channels` members) are F10's plugins. The background MCP task tools are F12's.
- The control subtypes reuse other families' behaviour: R45 sets what f04 owns for the Model and thinking, R49 reloads what F10 owns, R50 and R51 drive what F06 and F12 own. The row here owns the request, its reply and its correlation; the effect stays the other family's.
- The product variables `CLAUDE_CODE_<X>` and `CLAUDE_<X>` of these rows are read as `RYUZI_<X>`; MCP-named variables keep their names (ADR 0004).

## Current state

The survey of 2026-12-17 traced 71 capabilities in F11 (notes in the run's research folder of the main checkout, `ref-f11-f13-f14.md` and its detail file).

- The MCP client over stdio and Streamable HTTP is built and tested: scopes, `.mcp.json` approval, strict configuration, list changes, `roots/list`, faults, a server's own 403 and the discovery that ends at needs-auth (`apps/cli/tests/mcp_http.rs`, `apps/cli/tests/terminal_mcp.rs`, `apps/cli/tests/print/mcp_scopes.rs`, `apps/cli/tests/common/mcp.rs`, `apps/cli/tests/common/mcp_project.rs`).
- `--mcp-config` takes one file only. Ryuzi refuses inline JSON, several files and the entry fields it does not read (`timeout`, `alwaysLoad`, `oauth`, `headersHelper` and others), and refuses to start a server whose tool names would collide with another's; no ADR records these refusals.
- `mcp add` and `mcp remove` are built (`apps/cli/tests/cli_mcp.rs`), and `mcp serve` with Read alone; `mcp list`, `get`, `add-json`, `login`, `logout`, `reset-project-choices` and `xaa` are only names the parser knows (`apps/cli/src/adapters/input/cli/hidden.rs`).
- Ryuzi has no SSE or WebSocket client, no proxy handling for MCP, no resource tools, no sign-in past discovery, and it declares `elicitation` but answers `elicitation/create` with -32601.
- The control protocol is not built: a `control_request` line is read as unsupported input (`apps/cli/src/adapters/input/print/records.rs`). 15 of the 49 protocol fixtures are compared by no test.
- The verbatim register part of this family is [research/register.md](research/register.md), and the interaction contract part is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Protocol keys and shapes stay as the reference writes them; only values that name the product change (ADR 0037). MCP over HTTP and its sign-in state follow ADR 0050.
- A control reply carries the `request_id` of the request it answers, and a request that a client cannot answer ends with the recorded non-interactive outcome (ADR 0063, "What a client can answer").

## Approaches considered

1. **One row per observable capability, with the control subtypes grouped by who sends them and what they act on (chosen).** The 128 control subtypes share 22 rows. A script author's requests are `in`; a host's own interface requests wait for Ryuzi's hosts. The surface list still names every subtype.
2. One row per control subtype. Rejected: 128 rows, most of them a host's interface requests that differ only in a name and share one scope.
3. Giving each control subtype to the family of its effect (`set_model` to F04, `rewind_files` to F06). Rejected: the root spec names "the stream-json control protocol and its subtypes" as F11's subject, and the other families' surface lists leave every control subtype here.

## Design

### Ownership in this family

- F11's root options are the ones whose effect is the MCP client or the control protocol: `--mcp-config`, `--strict-mcp-config`, `--channels`, `--dangerously-load-development-channels`, `--await-initialize`, `--initialize-fields`, `--sdk-url` and `--await-claim`. `--permission-prompt-tool` is F08's.
- The `mcp` subcommand, its subcommands (with `mcp xaa`) and their options are F11's, written `<subcommand path> <flag>` (product-parity/D45).
- Every control subtype is F11's (the root spec's subject "the stream-json control protocol and its subtypes"), including `success` and `error`, which are subtypes of `control_response`. `success` is also a result subtype (`result/success`, F01's); the control item is the bare subtype, so the two items do not collide.
- The tool-server resource tools and RefreshMcpTools are F11's ("MCP clients and servers"). ReadWidgetContext reads an MCP App's view, so it is F11's too.
- A managed allowlist or denylist of servers (`allowedMcpServers`, `deniedMcpServers`) is F11's; the key that locks the whole surface to managed sources (`allowManagedMcpServersOnly`) is F09's (f09/R30).
- A host's interface requests, the vendor's connectors, cloud Sessions, browser and voice requests are F11 items because they are control subtypes or MCP configuration; their scope follows the host or hosted service they serve (product-parity/D5, D17, D19).

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F11 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A malformed stdin line, a `control_response` for a request nobody sent, and a reply after stdin closed change nothing; no uncorrelated result reaches the Session (R40, R43). The fixture records the reply with an unknown `request_id` and stdin closed while a request waits; it does not record a malformed line or `control_cancel_request`.
- A server that fails to start or dies is shown as failed in `system/init`, `/mcp` and `mcp list`, and the run goes on without its tools (R6, R21, R27).
- A server's text, a tool result or an elicitation never grants permission; a call still goes through the permission rules of F09 and the prompts of F08.
- An option or a subcommand Ryuzi parses without an effect is refused with `ryuzi: unsupported invocation` and exit 1 until its row is delivered (f01/R9 owns the parse).
- A request that only a host can answer, sent to a run without a host, is answered as the reference answers it with no host attached, as the fixture records; Ryuzi does not invent a host's answer.

## Testing decisions

- The seams are those of the root spec. AS1 for print mode with `--mcp-config`, the `mcp` subcommands and the control protocol over stdin and stdout. AS2 on conhost for the `/mcp` panel, the project server question and Escape during a call (ADR 0001). AS5 with the controlled peer `tools/mcp-peer` for each transport, malformed input, list changes, sign-in and disconnect, and a second client driving `mcp serve`.
- The control protocol is compared against `tests/fixtures/protocols/stream-json-control-requests.json` with the mock Provider: each request's reply, its `request_id`, and the records around it.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 35 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 35.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | Every control subtype is an F11 item, `success` and `error` included: the root spec removes the names that are also message subtypes from the call-site list, which removes `success`, so it is added back as the `control_response` subtype it also is (run notes, 2026-12-18); the items are the union of the 111-name list and the 90 call-site names, plus `success`, 128 in all | F11 owns all 128; each subtype goes to the family of its effect | F11 owns all 128 | orchestrator, under the owner's delegation (2026-12-18) |
| D2 | The 128 control subtypes share 22 rows, grouped by who sends them and what they act on | grouped; one row each | grouped | agent's call |
| D3 | A host's interface requests (R55), the plugin UI surfaces (R56), browser and voice requests (R57), cloud and remote requests with `--sdk-url` (R58), the vendor's connectors (R34), MCP Apps (R35), host credential refresh (R53) and the desktop list scope (R32) are `deferred: server and web-app phase` under product-parity/D5, product-parity/D17 and product-parity/D19, because they serve a host or a hosted service that Ryuzi's own hosts would replace | deferred; in; not-copied | deferred | agent's call |
| D4 | Feedback, survey answers and message ratings to the vendor (R59) are `not-copied: vendor-hosted` under ADR 0038, which reports a command that serves the vendor's hosted service unavailable and names `/feedback` | not-copied; deferred | not-copied | agent's call |
| D5 | `mcp add-from-claude-desktop` (R30) is `deferred: further platforms phase` under product-parity/D16: the reference offers it on Mac and WSL only, and an explicit import is in scope by the root spec's product rules | further platforms; not-copied as another application's profile | further platforms | agent's call |
| D6 | XAA (R24) and RefreshMcpTools (R20) are `in`: each is behind a variable a user can set locally (`CLAUDE_CODE_ENABLE_XAA`, `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS`), by the run's rule on vendor flags | `in`; not-copied under D46 | `in` | agent's call |
| D7 | The internal switches of R39 are withdrawn under product-parity/D23: two (`CLAUDE_AGENT_SDK_DISABLE_MCP_MANIFESTS`, `DEBUG_CLAUDE_AGENT_SDK`) are read only by the Agent SDK's client code bundled in `chunk-reem340j.js`, which runs in the client's process and not in the CLI, and the others change only the client library, a Linux cgroup, a hosted worker's diagnostics, an internal server or debug log files | withdrawn; in | withdrawn | agent's call |
| D8 | The `streamable-http` alias, inline `--mcp-config` JSON, several files and the entry fields Ryuzi refuses are gaps of R1 and R7, not deviations: no ADR records the refusals, so the reference's behaviour stands (product-parity/D3) | gaps; deviations without an ADR | gaps | agent's call |
| D9 | Ryuzi's refusal of a server whose tool names would collide is a gap of R17, for the same reason as D8 | gap; deviation | gap | agent's call |
| D10 | The env-var items of F11 are the names of the two env-var searches that hold `MCP`, `SDK`, `ENTRYPOINT` or `XAA`, read one by one; names of hosts, plugins, the browser, remote work and background tasks that hold those words are left to their families (research/surface.md, Completeness) | this reading; every name of the searches | this reading | agent's call |
| D11 | `CLAUDE_CODE_ENTRYPOINT` and the SDK identification variables (R54) are F11's, because they name the programmatic client; the hook and server processes that receive an entrypoint are F10's and R6's | F11; F10 | F11 | agent's call |
| D12 | Channels (R33) are `Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46)`: the reference skips every channel server unless the vendor's flag `tengu_harbor` (default off) is on, the organisation policy `allow_channels` that the vendor's service sends allows it, and the Provider is the vendor's own (`chunk-sfa19kb1.js`, `chunk-3j6a2jhb.js`). `--channels` only names the servers. The flag service's environment override `CLAUDE_INTERNAL_FC_OVERRIDES` has a reader that no module calls (`chunk-48dbct1s.js`), so no option, variable or setting turns channels on locally. The channel items keep R33 as their owning row | not-copied under D46; `in` | not-copied under D46 | R10 verifier, by the run's rule on vendor flags |
| D13 | `mcp serve` over HTTP with its `--result-format` (R37) and the session tunnel (R38) are withdrawn under product-parity/D46: the function that offers these options is compiled as `function CXe(){return!1}` (chunk-qwxbhscz.js), so no user or script can reach them. A run of 2.1.358 on 2027-01-01 answers `error: unknown option '--transport'` | withdrawn; in for R37 and deferred for R38 | withdrawn | agent's call |
| D14 | XAA (R24) is withdrawn under product-parity/D50: the reference removed it in 2.1.352 with its command, option, entry member, setting and variable. This replaces D6 for R24; RefreshMcpTools (R20) stays `in` | withdrawn; build what 2.1.337 had | withdrawn | agent's call |
| D15 | R6, R13, R16, R17, R21, R22, R27, R36 and R42 say more than before: what the changelog up to 2.1.358 changed (R6, R13, R16, R21, R27), and what 2.1.337 does and no row named (R17 the marks of an entry and a tool, R22 the two sign-in tools, R36 the folder that is not trusted, R42 the queued messages) | change the sentences; new rows for each | change the sentences | agent's call |
| D16 | R60, R61 and R62 are new capabilities of the changelog. The reference leaves skills of tool servers out for third-party Providers unless an administrator turns them on; Ryuzi offers them for every Provider, because its only intended difference is access that does not depend on the Provider (product-parity/D1), and the managed setting still turns them off. Whether R62 is in the first release is asked in ticket 63 | in for every Provider; only where the reference offers them; deferred | in for every Provider, R62 after the owner's answer (D18) | agent's call |
| D17 | `set_proactivity_level` moves from R55 to R45: any stream-json run whose `initialize` carries `proactivity` is answered (`chunk-hmb9b88s.js`, `vBl`), so it serves a script author and not only a host | R45; R55 deferred | R45 | agent's call |
| D18 | The events of a tool server (McpEvents, R62) are `deferred: after the first release` under product-parity/D52, ticket 63 is cancelled and ticket 45 holds the row: the vendor offers them as an opt-in beta of its own plans, and no published MCP revision that Ryuzi speaks has their methods | deferred; in the first release | deferred | owner ruling (2027-01-01) |
| D19 | A client that asks for a sign-in to the vendor's Console gets an error with one line that names the API key (ADR 0104), and the warning of ADR 0014 is one line on stderr, because the reply keeps the reference's keys | refuse; treat it as a question for the key | refuse | owner ruling (2027-01-01); the place of the warning is the agent's call |
| D20 | The entrypoint, the SDK version and the client's name go into the `User-Agent`, and the name into `x-client-app`, of a request with an Anthropic API key, also at a base URL of the user's own (ADR 0037, amended 2027-01-01). Requests of a subscription and of every other Provider stay as they are. Of the 40 start-up marks Ryuzi writes those of steps that it has | this; every Provider; no suffix at all | this | owner ruling (2027-01-01); the marks are the agent's call |
| D21 | The two session-state variables of R54 are built under f01/R37, so R54 is no longer without proof. `CLAUDE_CODE_EMIT_STARTUP_TIMING` moves to R39, because it only fills an analytics event, and `CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS` to R55, because it acts for a desktop host alone | move the two; keep all in R54 | move the two | agent's call |
| D22 | The reload requests (R49) and the Session requests (R50) are cut by what exists: 64, 65 and 66 build what Ryuzi can do today, and 40 and 41 wait for tickets of other specs. The queue of a stream-json run exists, so 66 waits only for `interrupt` | cut; wait as a whole | cut | agent's call |
| D23 | `mcp serve` runs a client's calls without a question, as 2.1.358 was recorded to do, but a deny rule stops a call, and WebSearch still needs an allow rule (R36, ADR 0112). Ask rules, the permission mode and PreToolUse hooks do not stop a call, as in the recording | this; the same as the reference, without deny rules; all permission checks | this | owner ruling (2027-01-02) |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 35).

## Out of scope

- The stream-json record shapes and the message subtypes (F01).
- The permission prompts of tool-server tools and `--permission-prompt-tool` (F08); permission rules, managed-only locks and workspace trust (F09).
- A server's prompts as slash commands (F03), plugins' servers and hook events (F10), background MCP tasks (F12).

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0014](../../adr/0014-providers-and-subscription-login.md), [0037](../../adr/0037-keep-protocol-keys-and-substitute-product-values.md), [0038](../../adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), [0046](../../adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md), [0050](../../adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md), [0052](../../adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), [0063](../../adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md), [0064](../../adr/0064-name-a-whole-tool-server-in-a-permission-rule-by-its-owner.md), [0065](../../adr/0065-start-user-and-local-tool-servers-without-a-question.md), [0104](../../adr/0104-refuse-a-console-sign-in-and-print-a-long-lived-token-once.md), [0106](../../adr/0106-offer-a-feature-for-every-provider-where-the-reference-leaves-some-out.md), [0112](../../adr/0112-keep-deny-rules-and-the-consent-for-a-search-in-mcp-serve.md)
