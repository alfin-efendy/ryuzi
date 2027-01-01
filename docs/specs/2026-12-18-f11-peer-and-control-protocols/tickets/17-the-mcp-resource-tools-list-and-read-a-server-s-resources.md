---
id: f11-peer-and-control-protocols/17
type: story
title: "The MCP resource tools list and read a server's resources"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [mcp/resource-tools]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The MCP resource tools list and read a server's resources

## Outcome

ListMcpResourcesTool, ReadMcpResourceTool and ReadMcpResourceDirTool list and read a server's resources, save a binary blob to a file and list a directory resource. Demo path: ask the Model to list and read a peer's resources.

## Why

Ryuzi has none of the three resource tools. `tests/fixtures/protocols/mcp-stdio-tools-prompts-and-resources-print.json` records a peer's `resources/list` and the three tool names in the deferred-tool list, and `mcp-toolsearch-off-print.json` the names among the offered tools. No recording shows an input schema, a call, a result, a blob or a directory. Spec: f11-peer-and-control-protocols R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The cases are (a) tool search off: the `tools` entries of request 1 for the three tools, with their `input_schema`, and whether they are offered when no server declares resources; (b) each tool called against a peer that offers a text resource, a binary resource (`blob`) and a directory resource; (c) `ListMcpResourcesTool` with and without `server`, and with a server that does not exist; (d) a server that declares no resources; (e) a call that names an alias (`ListMcpResources`, `ReadMcpResource`, `ReadMcpResourceDir`). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a connected server, then the three tools are offered under the names `ListMcpResourcesTool`, `ReadMcpResourceTool` and `ReadMcpResourceDirTool`, with the input keys of the recording (a): `server` (optional, a string) for the first, and `server` and `uri` (strings) for the other two. Their descriptions are Ryuzi's own wording (ADR 0025). Verify: a test at AS5 compares the keys and types of fixture (a), and the tests of `mcp-stdio-tools-prompts-and-resources-print.json` and `mcp-toolsearch-off-print.json` still pass with the three names in their recorded places.
- [ ] AC3 Given a call of each tool, then its result equals recording (b) and (c). The functional part is compared verbatim: the listed resources with `uri`, `name`, `mimeType` and `server`, the text read, and the short error texts such as `Server "x" not found. Available servers: a, b`. A longer guidance paragraph that the reference adds to a result is Ryuzi's own wording (ADR 0025) and is compared by the facts it carries, such as the number of servers that were not contacted and the tool to call with `server`. Verify: a test at AS5 compares the fixtures.
- [ ] AC4 Given a binary resource, then the blob is saved to a file and the result names it, as recorded in (b). Verify: a test at AS5 compares the fixture and reads the saved bytes.
- [ ] AC5 Given a directory resource, then `ReadMcpResourceDirTool` lists its children one level deep, and a resource that is not a directory and a server that cannot list directories get the recorded errors. Verify: a test at AS5 compares the fixture.
- [ ] AC6 Given a server without resources and given a call that names an alias, then the tools answer as recorded in (d) and (e). Verify: a test at AS5 compares the fixtures.
- [ ] AC7 The ledger row of R19 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes. `tools/mcp-peer` serves no resources, so these tests use a test-local peer that serves the recorded resources, as `list_changed_peer` in `apps/cli/tests/common/mcp.rs` serves a recorded peer.

## Scope

Owns: mcp/resource-tools.
Touches shared: none.
Out of scope: the permission prompt of the tools (F08), and MCP Apps views (R35).

## Hints (may be stale)

- The tools are defined in `chunk-rk6sjbvx.js`. The directory tool sends a request that is not part of the standard resource methods, so the recording of (b) decides its method name and the capability a server declares for it.

## Open questions

None.
