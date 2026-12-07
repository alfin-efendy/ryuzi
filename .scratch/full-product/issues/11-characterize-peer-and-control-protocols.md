# C11: Characterize Peer and control protocols

ID: C11

Status: ready-for-agent

Milestone: M0

Families: F11

Seams: S1, S5

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Exchange a valid record, malformed record, scoped control reply and cancellation with a controlled peer.

- [ ] Record version/capability, framing, correlation and disconnect separately for each supported direction. Wave 7 covers the stdio MCP client, `mcp serve` and the stream-json control protocol; HTTP and SSE transports and authentication are open.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

Wave 7 assignments, measured as entries 1 to 6:

- [x] Print, piped, mock: `--mcp-config` with a project-owned stdio MCP test peer that records traffic. Record initialize (protocolVersion, capabilities, clientInfo), notifications/initialized, tools/list, and the tools/call made when the mock sends a tool_use for the peer's tool: entry 1.
- [x] Print, piped: the same peer returning a malformed JSON-RPC line, then an error response, then exiting mid-call. Record the tool_result, stderr and exit status: entry 2.
- [x] Print, piped: `--strict-mcp-config` with a workspace .mcp.json present; and whether project servers start in an untrusted workspace and in a trusted one: entry 3.
- [ ] `claude mcp serve` over stdio with a scripted client: the initialize response, tools/list, a malformed request, and stdin closed: entry 4.
- [ ] Print, piped: `--input-format stream-json --output-format stream-json --verbose` with control_request records (initialize, interrupt during a held stream, set_permission_mode) and an unknown subtype. Record the control_response records and their correlation by request_id: entry 5.
- [x] Print, piped, mock Bash tool_use: `--permission-prompt-tool` naming the test peer's tool, with allow and with deny replies. Record the control call's arguments and the outcome: entry 6. The test peer is [tools/mcp-peer](../../../tools/mcp-peer/README.md).

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- Comparator: the pinned 2.1.337 build. Its SHA-256 matched the pin before the first and after the last probe of each batch.
- Directories: each run got a new probe root under a dedicated probe directory on another drive than the account's home. Before each batch the runner checked that no directory between the probe directory and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The workspace (`ws`), profile (`CLAUDE_CONFIG_DIR`), app data and `TEMP`/`TMP` lie inside the probe root, which is also the home directory (`HOME`, `USERPROFILE`) and the workspace's parent. The peer's configuration and logs are in the root's `mcp/` folder.
- Environment: built from scratch. It has a minimal `PATH` (system32, Windows, Wbem, WindowsPowerShell; no git) and `NO_COLOR=1`. Telemetry, nonessential traffic and the autoupdater are off, and `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` is set. `ANTHROPIC_MODEL` is not set. The key is a random dummy `sk-ant-api03-{80 hex}-c11w7probeA`, and the base URL points at [mock-provider](../../../tools/mock-provider/README.md). Git for Windows is installed at its default location.
- Proxy: `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:19170`, the port assigned to this runner. A logger held the port and refused every request with 403. Its log shows only the driver's own liveness checks; no comparator or peer process connected to it.
- Peer: [mcp-peer](../../../tools/mcp-peer/README.md), a stdio MCP server built from this branch. It logs every line it receives and sends, and the names (not values) of its environment. Its faults are counted per process; `--faults-once` keeps a restarted process free of faults.
- Print runs: stdin is a pipe closed at once, stdout and stderr are piped, and the process has a hidden console of its own. The profile's `.claude.json` holds only the workspace's trusted `projects` entry, except in the untrusted cases of entry 3, whose profile starts empty.
- Mock, print runs: one `--queue-events` script per `tool_use` turn and no other option. Every later request gets the mock's default reply `Mock reply.`.
- Runs and agreement: every case ran twice in separate fresh probe roots. After normalizing paths, the project key, UUIDs, ports, times, backup and session file names, the dummy key and the messaging pipe name, the runs agreed on stdout records without volatile keys, stderr, exit status, every request's model, tool names, roles and `tool_result`s, every peer log line without times, and every directory entry except the transient file-watch probe.
- Cleanup: no Credential Manager entry was created or removed (41 target names before and after each batch), no process was left behind, and no connection left loopback. The probe roots were removed after export.
- Hygiene: every capture was scanned for the account name, host name, home path and real-profile names. None matched, so nothing was redacted. Each capture holds the run directories, the driver (`driver/`), the guard log, the batch logs and a `PROBE.md` with the agreement check.

### Entries

1. **MCP client lifecycle, print.** [mcp-client-lifecycle-print](../../../fixtures/protocols/mcp-client-lifecycle-print.json), evidence `a2299409-1af5-41ab-bfe9-f291291b1668`.
   - Invocation: `-p "Use the peer." --mcp-config {root}\mcp\config.json --output-format stream-json --verbose`, with and without `--allowedTools mcp__peer__echo`. Mode: default. Preconditions: one stdio server `peer`; the mock sends a `tool_use` of `mcp__peer__echo` with `{"text": "hello 1"}`.
   - Start-up: the server starts at launch, in the workspace, and is initialized before the first request. It receives `server/discover` (id `server-discover-probe-1`, `_meta` protocol version `2026-07-28`, client info and capabilities), then `initialize` (id 0, `protocolVersion` `2025-11-25`, capabilities `roots.listChanged` and `elicitation.form`/`url`, `clientInfo` name `claude-code`, title, version 2.1.337, description and website), then `notifications/initialized` and `tools/list` (id 1). A -32601 answer to `server/discover` does not stop the connection.
   - Call: `tools/call` id 2 with `{"name": "echo", "arguments": {"text": "hello 1"}, "_meta": {"claudecode/toolUseId": "toolu_c11_000001", "progressToken": 2}}`. The result `[{"type": "text", "text": "echo: hello 1"}]` is the `tool_result` content unchanged. The assistant record adds `tool_use_meta` with the display name, the server's `serverInfo.name` and the tool name.
   - Offer: the MCP tool is not in the request's `tools`; its name ends the deferred-tool list of the first request's system-role message. Its description and schema are not sent. `system/init` lists it after the 24 built-in names, and `mcp_servers` gives `{"name": "peer", "status": "connected", "source": "dynamic"}`.
   - Environment: the server inherits the comparator's whole environment, including `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL`, plus 12 names such as `CLAUDECODE`, `CLAUDE_CODE_SESSION_ID`, `CLAUDE_PROJECT_DIR` and `CLAUDE_CODE_MESSAGING_SOCKET`.
   - Shutdown: stdin is closed at exit. Stderr is empty and the exit status is 0. Local app data gains one MCP debug log per server and launch.
   - Negative paths: without the allow rule the call is denied before the server is contacted (`system/permission_denied`, then the "requested permissions to use mcp__peer__echo" error `tool_result`, listed in `permission_denials`). A server that answers `initialize` with `1999-01-01` is marked `failed`; its stdin is closed at once, and the call gets `<tool_use_error>Error: No such tool available: mcp__peer__echo</tool_use_error>`. An answer of `2024-11-05` is accepted. Every case exits 0.
2. **MCP client faults, print.** [mcp-client-faults-print](../../../fixtures/protocols/mcp-client-faults-print.json), evidence `a2299409-1af5-41ab-bfe9-f291291b1668`.
   - Invocation: entry 1 with `--allowedTools mcp__peer__echo` and the peer's scripted faults, one call per queued `tool_use`.
   - Malformed line: a truncated JSON line before the real answer is skipped, and the call succeeds with the real answer. Only the comparator's MCP log notes it ("Ignoring non-JSON line on stdout").
   - Error response: -32603 `mcp-peer fault` becomes the error `tool_result` `mcp-peer fault`, without its code.
   - Exit mid-call: the call gets the error `tool_result` `Connection closed`. The next call starts the server again: `server/discover`, `initialize`, `notifications/initialized`, then `tools/call` with ids from 1 and no `tools/list`. With no next call, the server is not started again (control case).
   - No answer: with `"timeout": 3000` on the server entry, a call answered only by a truncated line ends with "MCP server \"peer\" tool \"echo\" timed out after 3s", and the server receives `notifications/cancelled` with `requestId` 2 and reason `SdkError: Request timed out`. Observed, not compared: 3024 to 3027 ms from the call to the cancellation.
   - Output: stderr is empty and every run exits 0 with `subtype` success. `system/init` reports the server connected; only the `tool_result`s show the faults.
3. **`--strict-mcp-config` and project servers, print.** [mcp-strict-and-project-servers-print](../../../fixtures/protocols/mcp-strict-and-project-servers-print.json), evidence `a2299409-1af5-41ab-bfe9-f291291b1668`.
   - Preconditions: the workspace's `.mcp.json` names stdio server `proj`; `--mcp-config` names `peer`. Trusted means the profile's `projects` entry for the workspace; untrusted means an empty profile.
   - Strict: `--strict-mcp-config --mcp-config` starts only `peer` (`source` dynamic). `--strict-mcp-config` alone starts no server. Without strict both start, `proj` (`source` project) listed first.
   - Trust: in print mode `proj` starts in an untrusted workspace as in a trusted one. The comparator neither asks nor records trust; `.claude.json` is written without a `projects` member.
   - Settings: `.claude/settings.local.json` with `disabledMcpjsonServers: ["proj"]` keeps it from starting in both trust states, and no MCP log is written. `enabledMcpjsonServers: ["proj"]` changes nothing.
   - Output: one request, `Mock reply.`, empty stderr and exit 0 everywhere. A started server gets the start-up sequence of entry 1 and end of file at exit; the workspace is unchanged.
6. **`--permission-prompt-tool` with an MCP tool, print.** [permission-prompt-tool-print](../../../fixtures/protocols/permission-prompt-tool-print.json), evidence `a2299409-1af5-41ab-bfe9-f291291b1668`.
   - Invocation: `--mcp-config` with the peer's tools `echo` and `approve`, `--permission-prompt-tool mcp__peer__approve`. The mock sends the Bash `tool_use` `mkdir marker` of C08 entry 1, which print mode would deny.
   - Control call: `tools/call` of `approve` with `arguments` `{"tool_name": "Bash", "input": {"command": "mkdir marker", "description": "Create a marker directory"}, "tool_use_id": "toolu_c11_bash01"}` and the usual `_meta`.
   - Allow: the answer `{"behavior":"allow","updatedInput":<input>}` as a text block runs the command. `marker/` is created, the result is `(Bash completed with no output)`, and the decision is recorded as `accept` from `user_temporary`.
   - Deny: `{"behavior":"deny","message":"Denied by mcp-peer."}` gives that message as the error `tool_result`, with `non_execution_kind` `permission-rule` and source `user_reject`. The call is listed in `permission_denials`, no marker is created, and no `system/permission_denied` record is written.
   - Invalid answer: any other text is a denial with "The permission prompt tool returned an invalid permission result. Expected {behavior: 'allow', updatedInput?: object} or {behavior: 'deny', message: string}. …".
   - Missing MCP tool: the run continues until the first question. Stderr then gets `Error: MCP tool mcp__peer__nope (passed via --permission-prompt-tool) not found. Available MCP tools: mcp__peer__echo, mcp__peer__approve`, no `result` record is written, and the exit status is 1.
   - Built-in name: `--permission-prompt-tool Bash` removes Bash from the tools, so the call gets "No such tool available: Bash. …"; exit 0.
   - Rules first: with `--allowedTools "Bash(mkdir marker)"` the rule allows the call, and the prompt tool is never called.
   - Offer: with a prompt tool, requests add `AskUserQuestion` to C08's 14 tools, and `system/init` adds `AskUserQuestion`, `EnterPlanMode` and `ExitPlanMode`. The prompt tool itself is hidden from the model and from `system/init`.

### Not covered (batch 1)

HTTP and SSE transports, OAuth and `mcp login`. Servers with prompts or resources in print mode, list-changed notifications, progress notifications and server-initiated requests (`roots/list`, elicitation, sampling). Faults at `initialize` or `tools/list`, repeated exits and any reconnection limit, server stderr, `isError` results. User-scope and local-scope servers, `enableAllProjectMcpServers`, managed policy, and the interactive approval of project servers (F03). `updatedInput` that differs from the input, `updatedPermissions`, and a prompt tool that fails or times out.

## Comments
