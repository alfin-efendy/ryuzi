---
id: f12-background-and-delegated-work/15
type: story
title: "A tool server's long call runs as an MCP task"
status: ready-for-agent
blocked_by: []
covers: [R36]
areas: [background-mcp-tasks]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: A tool server's long call runs as an MCP task

## Outcome

R36 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: call a tool of a mock tool server that exceeds CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS and follow it with McpTaskCheck.

## Why

The open work of R36. Spec: f12-background-and-delegated-work R36.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R36 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R36 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R36 holds in Ryuzi: A tool server's long call moves to the background as an MCP task, which McpTaskCheck, McpTaskShowQuestion and McpTaskResumePolling follow, switched by `CLAUDE_CODE_DISABLE_MCP_TASKS`, `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND` and `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R36 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: background-mcp-tasks, and the state and proof of the ledger rows of R36.
Touches shared: none.
Out of scope: the MCP client itself (F11).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
