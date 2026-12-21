---
id: f12-background-and-delegated-work/61
type: story
title: "Show an MCP question and resume stopped polling"
status: ready-for-agent
blocked_by: [15]
covers: [R36]
areas: [mcp-task-interaction]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 61: Show an MCP question and resume stopped polling

## Outcome

Demo path: Observe a Task requesting input, then ask to resume tracking a stopped Task.

## Why

The user must see the question and control resumption. Spec: f12-background-and-delegated-work R36.

## Interfaces

Consumes (exists at this ticket's base):
- `MCP Task lookup by local id with server id, polling status, result and cancellation` (from 15)
- ToolSearch and the shell question UI (existing).
Produces (exact, because later tickets and the ledger build on it):
- `McpTaskShowQuestion` and `McpTaskResumePolling` with string `task_id`

## Acceptance criteria

- [ ] AC1 Given a peer returning input_required, record discovery, the question notification and a missing-id call in `bg-mcp-question-print.json`. Match what print mode can show without a person. Verify: AS3 print replay and AS2 controlled Ryuzi question and dismissal with the real id against `chunk-aq3250h6.js` (D, hasWaitingCard). Compare question content, whether a user can answer and server traffic.
- [ ] AC2 Given an explicit request to resume, capture the offer and unknown-id answer in `bg-mcp-resume-print.json`. Exercise TaskStop followed by resume against a still-running peer and one already finished. Preserve tracking separately from remote cancellation. Verify: AS3 compare status, errors and renewed polling against `chunk-4e1etxq9.js` (McpTaskResumePollingTool) and the peer trace.
- [ ] AC3 Add proof to R36. Retain gaps for missing F01 records, F02 question actions and unfinished siblings. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use an absolute py314 python.exe with a script argument via `--mcp-config` and no shell prefix. `chunk-bh762e2f.js` uses shell false in StdioClientTransport.start and cm exempts resolved .exe files. Script the stdio peer locally. Save its methods, ids, parameters and replies with the mock Provider trace under tests/fixtures/background/. The mock cannot substitute a generated Task id in a later tool call. Record discovery, a missing id and a real launch. Use the returned id in a scripted Ryuzi Provider test for live calls. Mark these paths as read from source and not measured in R36.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: mcp-task-interaction.
Touches shared: MCP registry and question display.
Out of scope: F02 keybindings and F11 transport.

## Open questions

None.
