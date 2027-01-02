---
id: f11-peer-and-control-protocols/46
type: story
title: "mcp serve runs the listed tools beyond Read as recorded"
status: ready-for-agent
blocked_by: [30]
covers: [R36]
areas: [mcp/serve-stdio]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 46: mcp serve runs the listed tools beyond Read as recorded

## Outcome

A client of `ryuzi mcp serve` can call each built-in tool that Ryuzi already runs for a Provider, not only Read. Each call answers as the comparator's `mcp serve` answers it. Demo path: in a trusted workspace, pipe an `initialize`, a `notifications/initialized` and the `"tools/call"` of Glob that AC1 records to `ryuzi mcp serve`, and compare the answer line with the recording.

## Why

`"tools/list"` offers 24 tools, but `"tools/call"` runs only Read and answers `Tool <name> not found` for the other 23. `tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json` records the comparator running them. It runs every listed tool and checks no permission. Ryuzi runs them without a question too, but a deny rule stops a call, and WebSearch needs an allow rule (ADR 0112). Spec: f11-peer-and-control-protocols R36, with ADR 0025, ADR 0079, ADR 0037 and ADR 0112.

## Interfaces

Consumes (exists at this ticket's base):
- The stdio MCP server of `ryuzi mcp serve` (from 30).
- The built-in tools that Ryuzi runs for a Provider, with their permission checks (existing). `mcp serve` uses the check of the deny rules alone.
- `tests/fixtures/protocols/mcp-serve-stdio.json` and its test `mcp_serve_stdio` (existing).
Produces (exact, because ticket 47 compares the other ten tools against it):
- tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json: one case for each of the 23 tools other than Read. Each case holds the request lines, the answer lines, the requests the mock Provider received, stderr, the exit status, the processes left after exit and the directory entries after exit. A case that the harness cannot run is listed under the member `notRecorded` with its reason.
- `the check of a client's call`: one function that every `"tools/call"` passes before its tool runs. A deny rule refuses the call, and WebSearch needs an allow rule (ADR 0112). Ticket 47 sends its ten tools through it.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json` holds calls of the 23 tools other than Read, the edge cases below, and cases with allow, deny and ask rules, modes and a blocking hook, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a `"tools/call"` of Glob or Grep after `initialize`, then the answer line equals the recording, with the substitutions of ADR 0037. Ripgrep's own lines in a Grep answer stay as the fixtures under `tests/fixtures/context/` keep them. Verify: a test at AS5 compares the fixture's Glob and Grep cases.
- [ ] AC3 Given a `"tools/call"` of Edit, Write or NotebookEdit, then the answer line and the workspace's files after exit equal the recording, with no allow rule and, where the fixture has the case, with a rule that allows the call (Ryuzi's local settings file, ADR 0005). Both answer the same, and the file is changed in both (cases `edit` and `write-new`). NotebookEdit without a Read answers `File has not been read yet` (case `notebookedit`), and after a Read it changes the file (case `notebookedit-after-read`). Verify: a test at AS5 compares the fixture's cases for the three tools.
- [ ] AC4 Given a `"tools/call"` of Bash, Monitor or TaskStop, then the answer line, the workspace's files after exit and the processes left after exit equal the recording, with no allow rule and, where the fixture has the case, with a rule that allows the call. Verify: a test at AS5 compares the fixture's cases for the three tools. The reference runs Bash and Monitor with no rule and leaves no process (cases `bash-*` and `monitor`). TaskStop answers `No task found with ID` also for the task that an earlier Bash call started, and that command runs to its end (case `taskstop-after-bash`).
- [ ] AC5 Given a `"tools/call"` of Agent or WebFetch (WebSearch is AC8), then the functional part of the answer line equals the recording, and the requests the mock Provider receives equal the recording in model, tool names, roles and `tool_result` contents. The prose of a request (a system prompt, a tool description, the summarizing instruction of WebFetch) is Ryuzi's own wording and is compared by the facts it carries (ADR 0025, ADR 0079). WebFetch sends no request to a domain-check service (ADR 0042). Verify: a test at AS5 compares the fixture's cases and the mock Provider's requests for the two tools.
- [ ] AC6 Given a `"tools/call"` of Skill or ToolSearch, then the answer line equals the recording where it holds names, ids, paths and counts, and carries the same facts where it holds a tool's description or guidance prose (ADR 0025, ADR 0079). The recorded answers hold names and counts only, and neither tool asks the mock Provider (cases `skill` and `toolsearch*`). Verify: a test at AS5 compares the fixture's Skill and ToolSearch cases.
- [ ] AC7 The ledger row of R36 in `ledger.md` lists the new tests as proof. Its gap names only the ten tools of ticket 47, what ticket 62 builds, and the cases the fixture lists as not recorded. Its ticket cell moves to `f11-peer-and-control-protocols/47`. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC8 Given a `"tools/call"` of WebSearch with a WebSearch allow rule and a loopback double of the search service at `RYUZI_EXA_URL` that returns the results of the recording's search, then the answer carries the same result text and the same public links as the recording, and the mock Provider receives no request for the search. Without a WebSearch allow rule, the call is refused and nothing is sent (ADR 0057, ADR 0053). The reference does not refuse it (case `websearch`), and ADR 0112 keeps the difference. Verify: a test at AS5 compares the result text and links of the fixture's WebSearch case, and checks the mock Provider's request log and the double's request log.
- [ ] AC9 Given a `"tools/call"` before `initialize`, or one whose arguments do not match the tool's input schema, then the answer line equals the recording. Verify: a test at AS5 compares the fixture's cases.
- [ ] AC10 Given a deny rule, when a client calls a tool that it covers, then nothing runs, no file changes and no request is sent. The answer is a result with `isError` true, and its text is the one that the Model gets in a print run for the same refused call (ADR 0112). The next call is answered as usual. Verify: a test at AS5 runs the calls of the cases `bash-write+deny`, `bash-write+deny-user`, `edit+deny`, `write-new+deny`, `webfetch+deny`, `websearch+deny` and `glob+deny` with their rules, and a Bash call of a sub-agent under the rule `Bash`.
- [ ] AC11 Given an ask rule, a `defaultMode` or a PreToolUse hook that blocks, then the call runs and its answer line equals the recording (cases `*+ask`, `*+mode-*` and `*+hook-blocks`). WebSearch is the exception of AC8. Verify: a test at AS5 compares the fixture's cases.

## Test seam

AS5 of the root spec: a second client drives `ryuzi mcp serve` over stdio, as `mcp_serve_stdio` does, with the mock Provider on loopback. `mcp_serve_stdio` is a guard and passes unchanged.

## Edge cases to pin

- The reference also runs a call that a deny rule covers (cases `*+deny*`). Ryuzi refuses it (AC10), so these cases are compared for their calls and rules and not for their answers.
- Write takes a path outside the workspace (case `write-outside`).
- A `"tools/call"` sent before `initialize` is answered as after it (case `before-initialize`).
- WebFetch with the address of a loopback port that nothing listens on answers `connect ECONNREFUSED 127.0.0.1:<port>` with `isError` (case `webfetch-dead`). WebSearch whose request fails answers `API Error: 400 <message>` with `isError` (case `websearch-fails`).
- A call whose arguments do not match the tool's input schema answers `Tool <name> arguments failed schema validation: ` and the issues, also for an unknown key (cases `bad-args-*`). An unknown tool is the JSON-RPC error -32603 `Tool <name> not found`.
- Work that a call leaves running in the background: the reference waits for the shell work after stdin closes, then exits 0 with no process left (case `bash-background`). Agent answers only when it has finished, also with `run_in_background` (case `agent-background`).
- Calls that arrive in one write run at the same time (cases `enter-then-exit` and `read-then-notebookedit`). A call that needs the one before it is written after that one's answer (the cases with `sentInTurn`, such as `exitworktree-after-enter-keep`).

## Scope

Owns: mcp/serve-stdio.
Touches shared: the dispatch of the built-in tools (called, not changed), and the `"tools/list"` entries of the tools that now run.
Out of scope:
- Running the other ten tools (47). Nine of them exist in Ryuzi by now: ListAgents, SendMessage, EnterWorktree, ExitWorktree, Workflow, CronCreate, CronDelete, CronList and ScheduleWakeup. ReportFindings is built by f08-actions-and-tools/21.
- A folder that is not trusted, and the options of `mcp serve` (62).
- Read's inputs other than `file_path`.
- The comparator's descriptions, schemas and metadata keys in `"tools/list"`: they are bundled assets, not recorded, and the descriptions are Ryuzi's own (ADR 0025).
- HTTP and `--result-format` (31).

## Hints (may be stale)

- `apps/cli/src/adapters/input/cli/mcp.rs`, module `serve`: `answer` runs only Read, through `Actions::mcp_read` in `crates/ryuzi-engine/src/application/tools/mcp.rs`. `definition` gives every other tool the description "Unavailable in this stdio server.", which no longer fits a tool that runs.
- `apps/cli/tests/common/mcp.rs::mcp_serve_stdio` shows how the fixture is driven and how `{ws}` is replaced. It writes one line and reads its answer before the next; a case of the new fixture may do the same, because the harness's whole-stdin write only limits the recording.
- Ryuzi's tool definitions are `TOOLS` in `crates/ryuzi-engine/src/application/tools/specs.rs`. Agent, TaskStop, Monitor and ToolSearch are in their own modules under `crates/ryuzi-engine/src/application/tools/`.
- The WebFetch fixtures under `tests/fixtures/settings/` show how the comparator was run with `skipWebFetchPreflight`.

## Open questions

None.
