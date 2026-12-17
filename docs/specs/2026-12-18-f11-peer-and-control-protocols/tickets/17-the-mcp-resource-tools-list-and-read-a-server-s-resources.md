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

Ryuzi has none of the three resource tools. Spec: f11-peer-and-control-protocols R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a server with resources, then the three tools are offered with the recorded names, aliases and input schemas. Verify: a test at AS5 compares `fixtures/protocols/mcp-stdio-tools-prompts-and-resources-print.json`.
- [ ] AC2 Given a call of each tool, then its result equals the recording, a binary blob is saved to a file, and a directory resource is listed. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a server without resources, then the tools answer as the reference does. Verify: a test at AS5.
- [ ] AC4 The ledger row of R19 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/resource-tools.
Touches shared: none.
Out of scope: the permission prompt of the tools (F08).

## Open questions

None.
