---
id: f11-peer-and-control-protocols/38
type: story
title: "Servers the client hosts exchange mcp_message"
status: ready-for-agent
blocked_by: [32]
covers: [R47]
areas: [control/sdk-servers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: Servers the client hosts exchange mcp_message

## Outcome

A server that the client hosts in its own process (an SDK server) exchanges MCP messages with Ryuzi through `mcp_message`, and `mcp_set_servers` replaces the set during the run. Demo path: name an SDK server in `sdkMcpServers` of `initialize`, let the Model call one of its tools, and answer the `mcp_message` requests.

## Why

Nothing records an SDK server, `mcp_message` or `mcp_set_servers`, and Ryuzi's MCP client speaks stdio and Streamable HTTP only. Spec: f11-peer-and-control-protocols R47.

## Interfaces

Consumes (exists at this ticket's base):
- The client state registered by `initialize`, with the names in `sdkMcpServers` and the settings in `sdkMcpServerConfigs` (from 32).
- The writer of a `control_request` of Ryuzi's own, with a new `request_id`, that waits for the client's `control_response` with that `request_id` and ends the wait when stdin closes (from 02, through 32).
- The MCP client's handshake, tool listing and tool calls over a transport, and the offer of a server's tools as `mcp__<server>__<tool>` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for SDK servers is recorded as the fixture tests/fixtures/protocols/stream-json-control-sdk-servers.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout that plays the in-process servers, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are an SDK server named at `initialize` and called by the Model; the `mcp_message` requests in both directions (the CLI's `initialize`, `notifications/initialized`, tools/list and tools/call, the client's reply under `mcp_response`, and a message that the server itself sends, which the CLI acknowledges with an empty `success`); a server that answers a call with an error; `mcp_set_servers` that adds an SDK server, replaces the set with another, adds a stdio server and removes every server; a client that closes stdin while a `mcp_message` waits; `CLAUDE_AGENT_SDK_MCP_NO_PREFIX` set, with the names offered and a rule for such a name; and `CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT` set to 2000, with a server that answers a call after 5 seconds, once with and once without `notifications/progress`. The members of `mcp_set_servers` that the reference marks `@internal` for a cloud broker (`hint`, `denied_tools`, `connect_in_background`) need a remote session and are not recorded. The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an SDK server named at `initialize`, then its tools are offered to the Model as `mcp__<server>__<tool>` and a call of one writes one `control_request` with `request_id` a new UUID, `request.subtype` `mcp_message`, `server_name` and `message` as recorded, and the tool's result is the `mcp_response` that the client's `success` carries. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a `mcp_message` request from the client, then the CLI delivers its `message` to the server's client side and acknowledges it with an empty `success` carrying the request's `request_id`. Given an error answer or no answer before stdin closes, then the call ends as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given `mcp_set_servers`, then the set that the request names replaces the held one during the run, the reply is as recorded, a removed server's tools are no longer offered, and the next Provider request carries the new offer as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R47 in `ledger.md` has the state `delivered`, names the new tests as proof and has no gap, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC6 Given `RYUZI_AGENT_SDK_MCP_NO_PREFIX`, then the tools of an SDK server are offered under their own names as recorded, a name that a built-in tool holds is handled as recorded, and a permission rule for the tool still finds it. Given `RYUZI_SDK_MCP_TOOL_IDLE_TIMEOUT`, then a call with no answer and no progress for that time ends as recorded (ADR 0004 names both). Verify: a test at AS1 compares the fixture.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records and request bodies around it.

## Scope

Owns: control/sdk-servers.
Touches shared: the MCP client's set of servers and its transport kinds (one new kind that sends its messages over the control protocol).
Out of scope: servers of the other transports (the tickets of R6 to R9), and the members of `initialize` that only cache a server's handshake (`sdkMcpServerManifests`; the ticket of R41).

## Open questions

None.
