---
id: f11-peer-and-control-protocols/63
type: story
title: "McpEvents lists and subscribes to events of a tool server"
status: draft
blocked_by: []
covers: [R62]
areas: [mcp/events]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 63: McpEvents lists and subscribes to events of a tool server

## Outcome

With events turned on, the Model lists the event types that connected tool servers offer, subscribes to one after the user approved it, and is told when an event comes. Demo path: set `RYUZI_EXPERIMENTAL_MCP_EVENTS`, connect a peer that offers one event type, let the Model subscribe, and send one event from the peer.

## Why

2.1.349: "Added subscribing to events from MCP servers (opt-in beta on Pro, Max and Ultra)". 2.1.337 has none of it. What can be read of 2.1.358:

- The tool McpEvents takes `server`, `event`, `arguments`, `description`, `delivery` (`push` or `poll`) and `timeout_ms` (sdk-tools.d.ts 2.1.358). Without `event` it lists. To subscribe it needs `server` and `description`.
- The protocol methods `events/list`, `events/poll` and `events/stream`, and the notifications `notifications/events/active`, `event`, `heartbeat`, `error`, `terminated` and `list_changed` (strings 2.1.358). Their members stand in no text.
- The managed setting `disableMcpEvents`, and the variable `CLAUDE_CODE_EXPERIMENTAL_MCP_EVENTS`, which ADR 0004 names `RYUZI_EXPERIMENTAL_MCP_EVENTS`.
- A subscription ends with the conversation, at `/clear` and `/resume`, when a rule denies it, when the server is disabled, and when the mode switches to one that asks nobody although the subscription was approved by a person.

Spec: f11-peer-and-control-protocols R62.

## Interfaces

Consumes (exists at this ticket's base):
- The MCP client, the permission question of a tool call, and a background task with its notification to the Model (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-events-120x40.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with `CLAUDE_CODE_EXPERIMENTAL_MCP_EVENTS` set to `1` and a dummy API key: whether McpEvents is offered, its input schema, the client's requests to a peer that offers events, the question before a subscription, and what the Model gets when an event comes. When the tool is not offered without a vendor account, the fixture says so, and the criteria below rest on the strings and the tool types alone. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the variable is unset, or managed `disableMcpEvents` is `true`, then McpEvents is not offered and no request for events goes to a server. Verify: a test at AS5.
- [ ] AC3 Given the variable is set and no `event`, then McpEvents lists the event types of the connected servers, and names a server whose events could not be listed. Verify: a test at AS5 with a test-local peer.
- [ ] AC4 Given an `event`, a `server` and a `description`, then the user is asked, a yes subscribes, a no subscribes to nothing, and where nobody can answer the call is refused. Verify: a test at AS2 and a test at AS5.
- [ ] AC5 Given an event, then the Model gets it marked as data of its server and not as an instruction, and no event grants a permission. Verify: a test at AS5 reads the next request.
- [ ] AC6 Given one of the ends that Why names, or the deadline of `timeout_ms`, then the subscription ends, the server is told, and the Model is told where the strings say so. Verify: a test at AS5 for each end.
- [ ] AC7 The ledger row of R62 in `ledger.md` has the state `delivered` with the new tests as proof, and its gap names what no run could show. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec with a test-local peer that offers events, and AS2 for the question.

## Scope

Owns: mcp/events.
Touches shared: the notifications of background tasks (one more source).
Out of scope: events of channels (R33, withdrawn) and of the vendor's hosts, whose subscriptions no longer end after 30 minutes (2.1.352).

## Open questions

- Is McpEvents part of the first release? The reference offers it as an opt-in beta to its own subscribers, the protocol methods are in no published MCP revision that Ryuzi speaks, and it may not show itself without an account.
  - (a) No: R62 becomes `deferred: after the first release`, ticket 45 holds it, and this ticket is cancelled. Recommended: no public server offers events yet, and the wire may still change.
  - (b) Yes, for every Provider, off until `RYUZI_EXPERIMENTAL_MCP_EVENTS` is set. Then this ticket becomes `ready-for-agent` as it stands.
