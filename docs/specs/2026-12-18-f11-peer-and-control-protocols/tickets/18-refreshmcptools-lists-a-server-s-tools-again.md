---
id: f11-peer-and-control-protocols/18
type: story
title: "RefreshMcpTools lists a server's tools again"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [mcp/refresh-tool]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: RefreshMcpTools lists a server's tools again

## Outcome

When `RYUZI_ENABLE_REFRESH_MCP_TOOLS` is set, RefreshMcpTools lists the tools of one or every connected server again and reports what changed. Demo path: change a peer's tools, call the tool and read its report.

## Why

Nothing records RefreshMcpTools, and Ryuzi does not have it. Spec: f11-peer-and-control-protocols R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for RefreshMcpTools with its variable on and off is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the variable is off, then the tool is not offered. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given the variable is on and a peer whose tools changed, then the tool lists again for one server or for all, and its report equals the recording. Verify: a test at AS5 compares the fixture.
- [ ] AC4 The ledger row of R20 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/refresh-tool.
Touches shared: none.
Out of scope: `notifications/tools/list_changed` (delivered, R13).

## Open questions

None.
