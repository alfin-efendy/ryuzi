# mcp-peer

A controlled MCP server for characterization and offline checks. By default it answers newline-delimited JSON-RPC 2.0 on stdin and stdout; with `--listen` it serves the Streamable HTTP and legacy HTTP+SSE transports on a loopback address instead. It records everything it receives or sends, and can replace the answer to a chosen `tools/call` with a scripted fault. It is a test tool, never a peer offered to users.

```sh
cargo build --release --manifest-path tools/mcp-peer/Cargo.toml
```

Name the binary as a stdio server in an MCP configuration, for example `{"mcpServers": {"peer": {"command": "<path>/mcp-peer.exe", "args": ["--log", "<path>/peer.jsonl"]}}}`. Without `--listen` it opens no socket.

| Option | Effect |
| --- | --- |
| `--log FILE` | Append the JSON Lines log here (default: stderr). |
| `--name NAME` | `serverInfo.name` in the `initialize` result (default `mcp-peer`). |
| `--server-version V` | `serverInfo.version` (default: the package version). |
| `--protocol-version V` | The `protocolVersion` it answers. Without it, the client's requested version is echoed, or `2025-06-18` when the request names none. |
| `--tools echo,approve` | The tools `tools/list` offers, in this order (default `echo`). |
| `--decision allow\|deny\|invalid` | What `approve` answers (default `allow`). |
| `--fault N=KIND` | Repeatable. Replace the answer to this process's Nth `tools/call`, counting from 1. |
| `--faults-once FILE` | Apply the faults only in the process that creates FILE. A process started after it, such as a client's restart of the server, has none. |
| `--hold FILE` | Answer no `tools/call` before FILE exists. Over stdio the peer reads nothing while it waits; over HTTP it serves the other requests. |
| `--declare-list-changed` | Answer `initialize` with `capabilities.tools.listChanged` true. |
| `--declare-tasks` | Offer MCP Tasks: answer `initialize` with `capabilities.tasks` `{"list": {}, "cancel": {}, "requests": {"tools": {"call": {}}}}`, and list every tool with `execution.taskSupport` `optional`. The peer never creates a Task: a `tools/call` is answered as without it, and `tasks/get` and the other Task methods get -32601. |

Bad options print the message and the usage line on stderr and exit 2.

Requests and answers:

- `initialize`: `{"protocolVersion", "capabilities": {"tools": {"listChanged": false}}, "serverInfo": {"name", "version"}}`, with `true` under `--declare-list-changed`.
- `ping`: `{}`.
- `tools/list`: `{"tools": [...]}`. `echo` takes `{"text": string}`. `approve` takes `{"tool_name": string, "input": object, "tool_use_id": string}`, with the first two required.
- `tools/call`: one text block. `echo` answers `echo: <text>`. `approve` answers, as JSON text, `{"behavior":"allow","updatedInput":<input>}` or `{"behavior":"deny","message":"Denied by mcp-peer."}`, or the text `not a permission result` for `invalid`. An unknown tool gets error -32602 `Unknown tool: <name>`.
- Any other request, `server/discover` included, gets error -32601 `Method not found: <method>`.
- Notifications and responses get no answer. A JSON value that is not an object gets -32600 `Invalid Request` with id `null`. A line that is not JSON is logged and skipped.

Faults:

| Kind | Answer to the call |
| --- | --- |
| `malformed` | The truncated line `{"jsonrpc":"2.0","id":<id>,"result":{"content":[`, then the normal answer. |
| `malformed-only` | Only the truncated line. |
| `error` | Error -32603 `mcp-peer fault`. |
| `tool-error` | A result with `isError: true` and the text `mcp-peer tool error`. |
| `exit` | No answer; the process exits with status 3. |
| `hang` | No answer; the process keeps reading. A Streamable HTTP `POST` is held open until the client closes it; a legacy `POST` gets its 202 and no answer follows on the stream. |
| `slow:MS` | The normal answer, MS milliseconds after the call arrives. |
| `after` | Stdio only: the normal answer, right after the next call's. |
| `free` | The normal answer at once, whatever `--hold` says. |
| `status:CODE` | HTTP only: the status CODE (100 to 599) with the text body `mcp-peer status CODE`. |
| `expire` | HTTP only: the session ends and the call gets 404 `Session not found` (-32001), as for an expired session; later requests naming that session get 404 too. Over the legacy transport its stream ends and the call gets 404 `Could not find session`. |
| `drop` | HTTP only: the connection is closed without an answer. |

The HTTP-only faults are refused without `--listen`. Over HTTP, `malformed` sends its truncated line as the whole `application/json` body (the normal answer is dropped), or both lines as two events with `--post-response sse`.

The log has one JSON object per line, each with `type` and `tMs` (milliseconds since the process started):

- `start`: `epochMs`, `pid`, `args`, `faultsActive`, `cwd` and `envNames`, the sorted names (never values) of the environment the server was started with.
- `in`: `line` as received, `crlf` (whether it ended with CR LF), and `msg` or `parseError`.
- `out`: `line` as sent.
- `eof` when stdin ends (the process then exits 0), `exit` with `code` for the `exit` fault, and `readError` or `writeError`.

## HTTP mode

`--listen 127.0.0.1:0` serves on a loopback address given as IP:PORT (`[::1]:0` works too; a name such as `localhost` or a non-loopback address is refused, and port 0 picks a free port) and prints `listening http://<address>` on stdout once bound. It serves until it is killed. Name it by URL, for example `{"type": "http", "url": "http://127.0.0.1:<port>/mcp"}` or `{"type": "sse", "url": "http://127.0.0.1:<port>/sse"}`.

| Option | Effect |
| --- | --- |
| `--path /mcp` | The Streamable HTTP path (default `/mcp`). |
| `--post-response json\|sse` | Answer a `POST` that carries a request with one `application/json` body (default), or with a `text/event-stream` holding one `message` event per answer line, after which the chunked body ends and the connection stays open. |
| `--no-session` | `initialize` opens no session and sends no `Mcp-Session-Id`. |
| `--no-get-stream` | `GET` on the path gets 405 with `Allow: POST, DELETE`. |
| `--auth` | Every MCP request needs `Authorization: Bearer mcp-peer-token`, else 401 with `WWW-Authenticate: Bearer error="invalid_token", resource_metadata="<base>/.well-known/oauth-protected-resource<path>"`. Discovery metadata is served (below); no endpoint ever issues the token. |
| `--list-changed-at N` | When `tools/call` number N arrives, and before it is answered, send `notifications/tools/list_changed` as a `message` event on every open stream, `GET` and legacy alike. Logged as `notDelivered` when no stream is open. |
| `--tools-after-change LIST` | The tools `tools/list` offers after that notification. |
| `--method-status METHOD=CODE` | Repeatable. Every `POST` carrying the JSON-RPC method METHOD, such as `initialize`, gets the status CODE (100 to 599) with the text body `mcp-peer status CODE`, on the Streamable HTTP path and the legacy message URL alike. The peer never handles it: no session opens, and a refused `tools/call` does not count for `--fault`. |
| `--status-header 'NAME: VALUE'` | Repeatable. Add this header to every status answer, from `--method-status` or a `status:CODE` fault, for example `WWW-Authenticate: Bearer error="insufficient_scope", scope="mcp:write"`. |

Streamable HTTP, on the path:

- `POST`: `initialize` opens session `mcp-peer-session-<n>` (the `mcp-session-id` response header). A request naming a session the server does not know gets 404 with `{"jsonrpc":"2.0","id":null,"error":{"code":-32001,"message":"Session not found"}}`; a request with no session header is served. A body that is not JSON gets 400 with -32700 `Parse error`. Notifications and responses get 202 with no body.
- `GET`: a `text/event-stream` (chunked) that stays open until the client closes it or the session ends.
- `DELETE`: 200 for a known session, whose `GET` streams then end; 404 for an unknown one; 400 without the header.
- Other methods get 405.

Legacy HTTP+SSE: `GET /sse` opens a stream whose first event is `endpoint` with data `/messages?sessionId=legacy-<n>`. A `POST` to that URL gets 202 `Accepted` at once, and its answer follows as a `message` event on the stream; with a `slow` fault or `--hold` the answer is sent from another thread, so later `POST`s are not held up. A `POST` naming no open stream gets 404 `Could not find session`, and a body that is not JSON gets 400 `Invalid message`.

With `--auth`: `/.well-known/oauth-protected-resource` and `/.well-known/oauth-protected-resource<path>` serve `{"resource", "authorization_servers": [<base>], "bearer_methods_supported": ["header"], "resource_name": "mcp-peer"}`; `/.well-known/oauth-authorization-server` (and any path below it) serves authorization server metadata naming `<base>/authorize`, `<base>/token` and `<base>/register`, with PKCE `S256` and token endpoint authentication `none`. `POST /register` answers 201 with the submitted metadata plus `client_id` `mcp-peer-client`; `POST /token` answers 400 `invalid_grant`. `/authorize` is not served (404), and so is every `/.well-known/` path without `--auth`.

The HTTP log records, besides `start` and `exit`:

- `listening` with `addr`; `connect` with `conn` and the client address `from`; `disconnect`; `readError` and `writeError` with `conn`.
- `request`: `seq`, `conn`, `method`, `target`, `headers` as `[name, value]` pairs in arrival order and name case, `bodyUtf8`, and `msg` or `parseError`.
- `response`: `seq`, `status`, `headers` as sent, and `bodyUtf8`, or `stream: true` for an event stream.
- `event`: `seq` of the stream, `event` and `data`. `streamEnd`: `seq` and `by` (`server` or `client`).
- `held` and `clientClosed` for a request answered by `hang`, `dropped` for `drop`, and `notDelivered` for a notification with no stream to carry it.

The log holds whatever the client sent, including paths and argument values. Keep it with raw captures outside the repository.

Run its checks with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` set to a directory of your own: the `--faults-once` test makes and removes one folder there, and fails rather than fall back to a drive root or the home directory.

```sh
cargo fmt --check --manifest-path tools/mcp-peer/Cargo.toml
cargo clippy --all-targets --locked --manifest-path tools/mcp-peer/Cargo.toml -- -D warnings
cargo test --locked --manifest-path tools/mcp-peer/Cargo.toml
```
