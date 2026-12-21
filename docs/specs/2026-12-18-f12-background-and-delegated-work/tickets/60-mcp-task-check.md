---
id: f12-background-and-delegated-work/60
type: story
title: "Check a background MCP Task without excessive polling"
status: ready-for-agent
blocked_by: [15]
covers: [R36]
areas: [mcp-task-check]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 60: Check a background MCP Task without excessive polling

## Outcome

Demo path: Load McpTaskCheck and check the same pending Task four times.

## Why

Repeated checks have a cache and a separate limit. Spec: f12-background-and-delegated-work R36.

## Interfaces

Consumes (exists at this ticket's base):
- `MCP Task lookup by local id with server id, polling status, result and cancellation` (from 15)
- ToolSearch (existing).
Produces (exact, because later tickets and the ledger build on it):
- `McpTaskCheck` with string `task_id`

## Acceptance criteria

- [ ] AC1 With Tasks enabled and disabled, capture ToolSearch, the next offer and an unknown id in `bg-mcp-check-print.json`. Match schema, visibility and error flags. Verify: AS3 print replay.
- [ ] AC2 Given a live id, check status twice within 30 seconds. Reuse the first check with its age and repeat the lookup at expiry. Refuse the fourth check since the last user message. Check that a new message resets the count. Verify: AS3 peer method counts and controlled time against `chunk-gdzqt2f5.js` (A, C, _, byTask and too_many). Include an unreachable peer and ensure an unreachable result is evicted before retry (h.outcome and l.delete).
- [ ] AC3 Add 60 to R36 proof and retain the other gaps including F01 records. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use an absolute py314 python.exe with a script argument via `--mcp-config` and no shell prefix. `chunk-bh762e2f.js` uses shell false in StdioClientTransport.start and cm exempts resolved .exe files. Script the stdio peer locally. Save its methods, ids, parameters and replies with the mock Provider trace under tests/fixtures/background/. The mock cannot substitute a generated Task id in a later tool call. Record discovery, a missing id and a real launch. Use the returned id in a scripted Ryuzi Provider test for live calls. Mark these paths as read from source and not measured in R36. Compare status, age, reachability and reason to wait or stop checking.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: mcp-task-check.
Touches shared: deferred tool search.
Out of scope: changing the polling loop.

## Open questions

None.
