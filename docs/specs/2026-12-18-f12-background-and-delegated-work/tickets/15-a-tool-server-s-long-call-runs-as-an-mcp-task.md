---
id: f12-background-and-delegated-work/15
type: story
title: "Move a long MCP call into the background in print mode"
status: ready-for-agent
blocked_by: [13]
covers: [R36]
areas: [background-mcp-tasks]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Move a long MCP call into the background in print mode

## Outcome

Demo path: Start a slow tool on a local stdio server and observe the call return before its result arrives.

## Why

The Session must distinguish an outstanding call from a server Task. Spec: f12-background-and-delegated-work R36.

## Interfaces

Consumes (exists at this ticket's base):
- The F11 stdio client, TaskStop and notification Turns (existing).
- `The boolean switch RYUZI_AUTO_BACKGROUND_TASKS, read by print mode from the environment` (from 13)
Produces (exact, because later tickets and the ledger build on it):
- `MCP Task lookup by local id with server id, polling status, result and cancellation`

## Acceptance criteria

- [ ] AC1 Given a peer advertising Tasks for tools/call, request a Task and return a server id. Record the initial call, status polls (tasks/get), terminal result retrieval (capture whether tasks/result is used) and notification in `bg-mcp-task-print.json`. Compare with a peer returning an ordinary slow result and one without Tasks. Preserve the distinction between moving a call and negotiating a server Task. Verify: AS3 with a six-second operation, CLAUDE_AUTO_BACKGROUND_TASKS=1 and CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS=2000. Match actual transition times, ids, tool result and Turn boundaries.
- [ ] AC2 Repeat with each of CLAUDE_CODE_DISABLE_MCP_TASKS and CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND separately, then without automatic backgrounding. Match negotiation, foreground completion and tool visibility independently. Verify: AS3 peer traces against the same recording and `chunk-ca120nz4.js` (zO, xer) and `chunk-t1jddts1.js` (he).
- [ ] AC3 Given a live Task, interrupt during a pending call and after registration. Respect the observed cancellation boundary and never deliver the same result twice. Verify: AS3 controlled peer replay of the abort and tasks/cancel branches in `chunk-bh762e2f.js` around CreateTaskResultSchema. Mark injected cancellations as source only, not measured.
- [ ] AC4 Keep R36 partial for checks (60), questions and resumed polling (61), terminal moves (62) and missing F01 records. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

AS3 checks the server, tool, local id, outcome and result facts. Use an absolute py314 python.exe with a script argument via `--mcp-config` and no shell prefix. `chunk-bh762e2f.js` uses shell false in StdioClientTransport.start and cm exempts resolved .exe files. Script the stdio peer locally. Save its methods, ids, parameters and replies with the mock Provider trace under tests/fixtures/background/.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-mcp-tasks.
Touches shared: MCP call path and Task registry.
Out of scope: F11 transport changes and F01 stream definitions.

## Open questions

None.
