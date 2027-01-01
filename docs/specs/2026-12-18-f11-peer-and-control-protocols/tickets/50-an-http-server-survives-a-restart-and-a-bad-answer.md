---
id: f11-peer-and-control-protocols/50
type: bug
title: "An HTTP server survives a restart, a refused set-up message and a bad answer"
status: ready-for-agent
blocked_by: []
covers: [R7]
areas: [mcp/http-faults]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 50: An HTTP server survives a restart, a refused set-up message and a bad answer

## Outcome

A Streamable HTTP server keeps its tools when it restarts and no longer knows its session, when it refuses `notifications/initialized`, and when one answer is broken or late. Demo path: let the peer answer one call with status 400 and the text `Invalid session ID`, and read the peer's log: a new `initialize`, then the call once more with its answer.

## Why

The reference mended these faults: 2.1.353 "Fixed Claude Code not reconnecting to HTTP MCP servers that answer with errors such as "Invalid session ID" after a restart"; 2.1.348 "Fixed connectors sometimes having no tools when their server refused a setup message"; 2.1.340 "Fixed MCP tools staying unavailable after a slow reply from a remote server, calls hanging after a bad reply". ADR 0037 also lists the announcements of a failed server as not followed yet, and no ticket had them. Spec: f11-peer-and-control-protocols R7.

## Current behaviour

Read in `crates/ryuzi-engine/src/adapters/output/mcp/http.rs` and `crates/ryuzi-engine/src/adapters/output/mcp.rs`:

- `session_not_found` takes one answer alone for an ended session: status 404, `application/json`, and exactly the body `{"jsonrpc":"2.0","id":null,"error":{"code":-32001,"message":"Session not found"}}`. After any other answer the client goes on with the session that the server lost, and every later call fails.
- `initialize` sends `notifications/initialized` and returns its error, so a server that answers it with an error status is shown as failed and its tools are gone.
- A call answered with an event stream that holds no valid answer and stays open is waited for until the entry's `timeout`. Without a `timeout` nothing ends the wait but the user.
- A server whose first answer comes after the start-up limit of 30 seconds stays failed: in print mode for the whole run, in the shell until the user reconnects it in `/mcp`.

To reproduce the first: start a print turn with two calls against a peer that answers the second with status 400 and `Invalid session ID`.

## Interfaces

Consumes (exists at this ticket's base):
- The HTTP client, its session, the replay of a call after an expired session and its tests in `apps/cli/tests/mcp_http.rs` (existing).
- `tests/fixtures/protocols/mcp-http-server-403-print.json`, whose `cases[2]` holds the announcement of a failed server at start-up and after a call (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-http-robustness-print.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`. The cases are (a) a call that a restarted peer answers with status 400, 404 and 500 and a body that says `Invalid session ID` or `Session not found`, as text and as a JSON-RPC error; (b) status 400, 404 and 500, and a JSON-RPC error, to `notifications/initialized`; (c) a call answered with an event that is no JSON, and with an answer for another id, each with the stream left open, and the same as one `application/json` body; (d) an `initialize` and a `"tools/list"` answered after 35 seconds, with a call by the Model after that. Each case holds the peer's log, the call's result and the time it took. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a server that lost its session and says so in one of the forms of (a), then the client opens a new session and sends the refused call once more, as recorded. An answer that the recording does not treat as a lost session fails the call, and the call is not sent again. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a server that refuses `notifications/initialized`, then its tools are offered and can be called, as case (b) records. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the bad answers of (c), then the call ends with the recorded error within the recorded time, and the next call of the same server is answered. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given the late answers of (d), then the server's state and the later call are as recorded. Verify: a test at AS5 compares the fixture with a peer that waits; the test shortens the limit, as the unit tests do for `HEAD_LIMIT`.
- [ ] AC6 Given a server that failed at start-up, then the first request names it among the servers that failed to connect, and the result of a call that tried it again says so, at the places that `cases[2]` of `tests/fixtures/protocols/mcp-http-server-403-print.json` records. The sentences are Ryuzi's own and are compared by the facts they carry (ADR 0025, ADR 0079). What they promise holds: a call of one of its tools by name connects to the server again, as today, and so does a ToolSearch query that contains the server's name. Verify: a test at AS5 compares the places and the facts, and reads the peer's log after such a query.
- [ ] AC7 What works today stays: `expired_session_replays_the_refused_call_once`, `other_404s_do_not_repeat_the_call` and `a_call_the_server_may_have_acted_on_is_never_sent_again`. A change of one of them that the recording asks for is named in the pull request. Verify: `cargo test --test mcp_http` and the unit tests of the HTTP client pass.
- [ ] AC8 The ledger row of R7 in `ledger.md` names the new tests as proof, and its gap loses these faults. When nothing is left of the gap, the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer` with `--method-status` and its faults, observed through the requests it receives and the records Ryuzi writes. A test-local peer plays the bodies that `tools/mcp-peer` cannot send.

## Scope

Owns: mcp/http-faults.
Touches shared: `tools/mcp-peer` if an option is added for a case; its README then names it.
Out of scope: the `streamable-http` type name (07), the end of the `GET` stream (49), a 401 (20, 21, 57) and the legacy SSE transport (08).

## Open questions

None.
