---
id: f12-background-and-delegated-work/15
type: story
title: "A tool server's long call runs as an MCP task"
status: ready-for-agent
blocked_by: [13]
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

R36 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: in print mode with `RYUZI_AUTO_BACKGROUND_TASKS=1` and `RYUZI_MCP_AUTO_BACKGROUND_MS=2000`, call a tool of a test tool server that answers after 6 seconds. The call returns after about 2 seconds with a task id, then `McpTaskCheck` reports the task, and its end arrives as a task notification.

## Why

The open work of R36. Spec: f12-background-and-delegated-work R36. F11's spec leaves the background MCP task tools and their protocol use to F12 ("background MCP tasks (F12)").

Variable names. The reference reads `CLAUDE_CODE_<X>` and `CLAUDE_<X>`. Ryuzi reads `RYUZI_<X>` and never `CLAUDE_*` (ADR 0004). A recording sets the reference's name, and Ryuzi's test sets the Ryuzi name:

| Reference | Ryuzi |
|---|---|
| `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` | `RYUZI_MCP_AUTO_BACKGROUND_MS` |
| `CLAUDE_CODE_DISABLE_MCP_TASKS` | `RYUZI_DISABLE_MCP_TASKS` |
| `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND` | `RYUZI_DISABLE_MCP_TASK_BACKGROUND` |
| `CLAUDE_AUTO_BACKGROUND_TASKS` | `RYUZI_AUTO_BACKGROUND_TASKS` |

In the reference, a non-interactive run moves a tool server's call to the background only when `CLAUDE_AUTO_BACKGROUND_TASKS` is set, and an interactive run does so by default (`chunk-ca120nz4.js`, `fis`; `chunk-t1jddts1.js`, `he`). The default wait before the move is 120000 ms (`ke=120000`), and `0` turns the move off.

## Interfaces

Consumes (exists at this ticket's base):
- The MCP client and its stdio transport, which call a tool of a tool server (existing, F11's). The client does not yet speak MCP tasks: this ticket adds the task part, which no F11 ticket delivers.
- Deferred tools and `ToolSearch` (existing).
- `The boolean switch RYUZI_AUTO_BACKGROUND_TASKS, read by print mode from the environment` (from 13)
Produces (exact, because later tickets and the ledger build on it):
- The tools `McpTaskCheck`, `McpTaskShowQuestion` and `McpTaskResumePolling`, each with one input key, `task_id` (string); all three are deferred tools
- `ledger rows R36 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a test tool server that declares the MCP tasks capability and a tool that answers after 6 seconds, print mode with `RYUZI_AUTO_BACKGROUND_TASKS=1` and `RYUZI_MCP_AUTO_BACKGROUND_MS=2000`, when the Model calls that tool, then the call's result arrives after about 2 seconds and names a task id that `TaskStop` accepts, and the stream records show the task as the new recording tests/fixtures/background/bg-mcp-task-print.json shows. Verify: an AS3 test with the mock Provider and the test tool server.
- [ ] AC2 Given the call of AC1, when the server finishes the task, then a task notification with the tool's result reaches the Model, in the running Turn or in a notification Turn of its own, as the same recording shows. Verify: the same AS3 test.
- [ ] AC3 Given a background MCP task, when the Model loads `McpTaskCheck` with `ToolSearch` and calls it with the task's id, then the result is `{message, isError}` mapped to one text that names the task id and the status the server gave; a second check of the same task within 30 seconds does not ask the server again and says the answer is the earlier one, with its age in seconds; and a fourth check of one task in a row, with no user message between, is refused as too many. Verify: an AS3 test against the same recording and a mock clock (source: `chunk-gdzqt2f5.js`, `C=30000`, `_=3`).
- [ ] AC4 Given a background MCP task whose server reports an open question (status `input_required`), when the Model calls `McpTaskShowQuestion` with the task's id, then the result is as the new recording tests/fixtures/background/bg-mcp-question-print.json shows. Verify: an AS3 test with the mock Provider and the test tool server.
- [ ] AC5 Given a background MCP task that was stopped with `TaskStop`, when the Model calls `McpTaskResumePolling` with its id, then the client polls the task again and the result is as the new recording tests/fixtures/background/bg-mcp-resume-print.json shows. Verify: an AS3 test with the mock Provider and the test tool server.
- [ ] AC6 Given the interactive shell and the same tool call without any variable, when the call has run for 120000 ms, then the shell shows the call as a background task as the new recording tests/fixtures/background/bg-mcp-task-tty-120x40.json shows. Verify: an AS2 test on conhost (ADR 0001) with a mock clock for the wait.
- [ ] AC7 The ledger row of R36 names its new proof and carries the state the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, and an AS2 test for AC6. By ADR 0025, the tool names, the input keys with their types and the short functional result texts are compared verbatim. The tool descriptions and the guidance sentences in the `McpTaskCheck` result ("Tell the user, and do not check again unless they ask again" in the reference) are Ryuzi's own wording and are compared by the facts they carry: the task id, the status, the age of the answer and the limits of AC3.

Guards, true today and kept, and written with the feature: with `RYUZI_DISABLE_MCP_TASKS` or `RYUZI_DISABLE_MCP_TASK_BACKGROUND` set, or with `RYUZI_MCP_AUTO_BACKGROUND_MS=0`, the slow call is not moved: it returns the server's final result after 6 seconds, and no MCP task record is written.

## Edge cases to pin

- A server without the tasks capability: its slow call is not moved, whatever the switches say.
- A task the server cannot be reached for: `McpTaskCheck` reports it as unreachable, as the recording shows, and does not keep the failed answer.

## Scope

Owns: background-mcp-tasks, and the state and proof of the ledger row of R36.
Touches shared: the MCP client's call path (task-augmented calls and `tasks/get`, `tasks/result`, `tasks/cancel` requests); the tool offer (three deferred tools).
Out of scope: the rest of the MCP client (F11).

## Hints (may be stale)

- Fixtures of this row: none yet; the ticket records the reference first, through the harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`, with a stdio tool server of its own on loopback.
- Source: `chunk-gdzqt2f5.js` (McpTaskCheck), `chunk-aq3250h6.js` (McpTaskShowQuestion), `chunk-4e1etxq9.js` (McpTaskResumePolling), `chunk-ca120nz4.js` and `chunk-t1jddts1.js` (when a call moves).
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
