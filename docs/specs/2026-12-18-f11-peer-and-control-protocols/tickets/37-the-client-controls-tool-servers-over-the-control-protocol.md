---
id: f11-peer-and-control-protocols/37
type: story
title: "The client controls tool servers over the control protocol"
status: ready-for-agent
blocked_by: [02, 21]
covers: [R46]
areas: [control/mcp]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: The client controls tool servers over the control protocol

## Outcome

The client reads the servers' state (`mcp_status`), reconnects (`mcp_reconnect`), turns servers on or off (`mcp_toggle`), calls a tool (`mcp_call`), reads a resource (`mcp_read_resource`) and runs or clears a server's sign-in (`mcp_authenticate`, `mcp_oauth_callback_url`, `mcp_clear_auth`) over the control protocol. Demo path: start a run with one stdio server of `tools/mcp-peer`, write `mcp_status`, then `mcp_call` of one of its tools, and read the replies.

## Why

Nothing records the MCP control requests, and Ryuzi's reconnect and disable of a server exist only in the shell's `/mcp` panel, for a stdio server started at launch. Spec: f11-peer-and-control-protocols R46.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response`, one reply per request and correlated by `request_id` (from 02).
- The registration, loopback callback, token exchange, refresh and per-server store of a server's sign-in (from 21).
- The MCP client's start, reconnect and disable of a stdio server, its tool calls and `resources/read`, and the servers' states shown in `system/init` and `/mcp` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the eight requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-mcp.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), a stdio server and a Streamable HTTP server of `tools/mcp-peer` (`--listen`), no sign-in and nothing read from the user's home. The cases are `mcp_status` with a connected, a failed, a disabled and a needs-sign-in server; `mcp_reconnect` and `mcp_toggle` (`serverName`, `enabled`) of a connected, a failed, a disabled and an unknown server; `mcp_call` (`tool` named `mcp__<server>__<tool>`, `arguments`) of a tool that answers, a tool that returns an error result with and without `soft_error_result`, an unknown tool, and, with and without `check_permissions` `true`, a tool that a deny rule forbids, one that an ask rule covers, one that no rule names, and one that a `PreToolUse` hook refuses; `mcp_read_resource` (`serverName`, `uri`) with a `ui://` URI, with another URI and with an unknown server; `mcp_authenticate` (`serverName`, `redirectUri`, `redirectUriOnly`), `mcp_oauth_callback_url` (`serverName`, `callbackUrl`) and `mcp_clear_auth` (`serverName`) against a peer with `--auth`, with a script in place of the browser. The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. The members that serve a cloud worker (`liveReply`, and the staged-file members of `mcp_call`) need a remote session, which the harness cannot run, and are listed there. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `mcp_status`, then the reply is a `success` with the request's `request_id` and lists each server with the name and state that the recording gives, and the states agree with `system/init`'s `mcp_servers` (F01). Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given `mcp_reconnect` and `mcp_toggle`, then a failed or disabled server is started again or stopped as recorded, a refused request (an unknown server, a server that is disabled or that the project has not approved) is answered as recorded, and the next `mcp_status` shows the new state. This holds for the stdio and the Streamable HTTP server. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given `mcp_call`, then the tool runs on its server and the reply carries its result as recorded, with `soft_error_result` the error result of the tool, and an unknown tool is refused as recorded. Given `mcp_read_resource`, then a `ui://` resource is read with `resources/read`, a URI with another scheme is refused as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given `mcp_authenticate`, `mcp_oauth_callback_url` and `mcp_clear_auth`, then the first starts the sign-in flow of 20 and 21 and answers as recorded, the second completes it from the callback address, and the third removes the server's stored sign-in so that the server needs sign-in again; no token appears in a reply or in a profile file in the clear (ADR 0050). Verify: a test at AS5 compares the fixture and reads the profile after the run.
- [ ] AC6 Given `check_permissions` `true`, then `mcp_call` is decided as the Model's own call of that tool: by the rules, the mode and the `PreToolUse` and `PostToolUse` hooks, and a question goes to the client as `can_use_tool` (34) or refuses the call where no client can answer (`chunk-9p64a4yc.js`, the member's description). Without the member, a tool that a deny rule or the permission mode does not allow runs only as the recording shows. No result of a tool server changes a permission. Verify: a test at AS5 compares the fixture.
- [ ] AC7 The ledger row of R46 in `ledger.md` names the new tests as proof, and its gap, if any, names only the cloud-worker members of AC1; `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, with servers from the controlled peer `tools/mcp-peer`, observed through each `control_response`, its `request_id`, the requests the peer receives and the profile after the run.

## Scope

Owns: control/mcp.
Touches shared: the MCP client's start and stop of a server (the `/mcp` panel uses the same calls).
Out of scope: the sign-in flow itself (20 and 21) and the `/mcp` panel (R21).

## Hints (may be stale)

The shell's reconnect and disable are `StartedServer::reconnect` and `StartedServer::disable` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`. The reference accepts only `ui://` URIs in `mcp_read_resource` (`chunk-9p64a4yc.js`, the description of the request).

## Open questions

None.
