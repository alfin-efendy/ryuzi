# mcp-peer

A controlled stdio MCP server for characterization and offline checks. It answers newline-delimited JSON-RPC 2.0 on stdin and stdout, records every line it receives or sends, and can replace the answer to a chosen `tools/call` with a scripted fault. It is a test tool, never a peer offered to users.

```sh
cargo build --release --manifest-path tools/mcp-peer/Cargo.toml
```

Name the binary as a stdio server in an MCP configuration, for example `{"mcpServers": {"peer": {"command": "<path>/mcp-peer.exe", "args": ["--log", "<path>/peer.jsonl"]}}}`. It opens no socket.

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

Bad options print the message and the usage line on stderr and exit 2.

Requests and answers:

- `initialize`: `{"protocolVersion", "capabilities": {"tools": {"listChanged": false}}, "serverInfo": {"name", "version"}}`.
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
| `hang` | No answer; the process keeps reading. |

The log has one JSON object per line, each with `type` and `tMs` (milliseconds since the process started):

- `start`: `epochMs`, `pid`, `args`, `faultsActive`, `cwd` and `envNames`, the sorted names (never values) of the environment the server was started with.
- `in`: `line` as received, `crlf` (whether it ended with CR LF), and `msg` or `parseError`.
- `out`: `line` as sent.
- `eof` when stdin ends (the process then exits 0), `exit` with `code` for the `exit` fault, and `readError` or `writeError`.

The log holds whatever the client sent, including paths and argument values. Keep it with raw captures outside the repository.

Run its checks with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` set to a directory of your own: the `--faults-once` test makes and removes one folder there, and fails rather than fall back to a drive root or the home directory.

```sh
cargo fmt --check --manifest-path tools/mcp-peer/Cargo.toml
cargo clippy --all-targets --locked --manifest-path tools/mcp-peer/Cargo.toml -- -D warnings
cargo test --locked --manifest-path tools/mcp-peer/Cargo.toml
```
