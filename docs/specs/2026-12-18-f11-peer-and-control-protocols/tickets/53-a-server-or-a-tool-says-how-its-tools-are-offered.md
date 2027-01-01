---
id: f11-peer-and-control-protocols/53
type: story
title: "A server or a tool says how its tools are offered and approved"
status: ready-for-agent
blocked_by: [03]
covers: [R17]
areas: [mcp/tool-marks]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 53: A server or a tool says how its tools are offered and approved

## Outcome

A server entry with `alwaysLoad` `true` has its tools in the first request without a search, one with `false` never has, and a tool can mark itself as always loaded, name the words it is found by, or ask that a person approves each call. Demo path: add `"alwaysLoad": true` to a `--mcp-config` entry and read the `tools` of the first request.

## Why

Ticket 03 reads and keeps these fields, and no ticket acted on them. The reference's schema says for `alwaysLoad` (chunk-ct0ywn12.js): "all tools from this server are always included in the prompt and never deferred behind tool search", and that `true` also holds the start until the server is connected, for at most 5 seconds. A tool's `_meta` may hold `anthropic/alwaysLoad`, `anthropic/searchHint` and `anthropic/requiresUserInteraction` (chunk-mekvcn1j.js). An entry of a remote server may hold `tools` with a `permission_policy` of `always_allow`, `always_ask` or `always_deny` for each tool, which the reference turns into permission rules for a server of the command line or of a client, and not for one of a saved scope (chunk-vfkfdma5.js, `W4d` and `lmn`). Nothing in Ryuzi reads any of them. Spec: f11-peer-and-control-protocols R17.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields `alwaysLoad`, `tools` and `toolPermissions` (from 03).
- The offer of a server's tools, deferred or direct, ToolSearch, and the permission check of a tool call (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-tool-marks-print.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`. The cases are (a) an entry with `alwaysLoad` `true`, `false` and absent, with tool search on and off, and with a server that needs 3 and 8 seconds to connect; (b) a tool with `_meta` `anthropic/alwaysLoad` `true` and `false` on servers whose entry says the opposite; (c) a tool with `anthropic/searchHint`, found through ToolSearch by a word that stands only in the hint; (d) a tool with `anthropic/requiresUserInteraction` `true`, with an allow rule for it and with `--dangerously-skip-permissions`; (e) an `http` entry with each `permission_policy`, from `--mcp-config`, from the user scope and from `mcpServers` of the first `initialize`, with and without a rule that says the opposite. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `alwaysLoad` `true`, then the server's tools stand in the `tools` of the first request and not in the deferred list, and the first request waits for the server for at most 5 seconds, as (a) records. Given `false`, then they are deferred as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a tool whose own mark differs from its server's entry, then it is offered as (b) records. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given a search hint, then ToolSearch finds the tool and the deferred list shows it as (c) records. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given a tool that asks for a person, then no allow rule and no permission mode lets it run unasked, and print mode refuses the call, as (d) records. Verify: a test at AS5 compares the fixture, and a test at AS2 sees the prompt in the shell.
- [ ] AC6 Given a `permission_policy`, then the call is refused, asked about or allowed as (e) records. A deny or ask rule of the user or of managed settings wins over `always_allow`, and the policy of an entry in `.mcp.json` or a plugin never allows a call, whatever the recording shows, because a contribution of a project grants nothing (ADR 0052, the anti-goal of the spec). Verify: a test at AS5 for each value and each source.
- [ ] AC7 The ledger row of R17 in `ledger.md` names the new tests as proof, and its gap loses these marks. When nothing is left of the gap, the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests of the mock Provider. `tools/mcp-peer` lists no `_meta`, so these tests use a test-local peer.

## Scope

Owns: mcp/tool-marks.
Touches shared: the permission check of a tool call (one more source of an ask or a deny).
Out of scope: the same policy in `mcp_set_servers`, which uses the rules of AC6 once 38 builds that request, `anthropic/maxResultSizeChars` (52), `bareElicitationCapability` (60), and `role`, `displayName` and `orgMaxPermission`, which only the vendor's connectors and hosts set (R34, R55).

## Open questions

None.
