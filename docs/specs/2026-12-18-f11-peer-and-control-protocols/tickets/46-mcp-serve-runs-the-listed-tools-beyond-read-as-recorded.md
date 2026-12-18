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

`"tools/list"` offers 24 tools, but `"tools/call"` runs only Read and answers `Tool <name> not found` for the other 23. No recording shows the comparator running them (`tests/fixtures/protocols/mcp-serve-stdio.json`, "Not covered"). Spec: f11-peer-and-control-protocols R36, with ADR 0025, ADR 0079 and ADR 0037.

## Interfaces

Consumes (exists at this ticket's base):
- The stdio MCP server of `ryuzi mcp serve` (from 30).
- The built-in tools that Ryuzi runs for a Provider, with their permission checks (existing).
- `tests/fixtures/protocols/mcp-serve-stdio.json` and its test `mcp_serve_stdio` (existing).
Produces (exact, because the ten tools Ryuzi does not build yet are compared against it once their tickets build them):
- tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json: one case for each of the 23 tools other than Read. Each case holds the request lines, the answer lines, the requests the mock Provider received, stderr, the exit status, the processes left after exit and the directory entries after exit. A case that the harness cannot run is listed under the member `notRecorded` with its reason.

## Acceptance criteria

- [ ] AC1 The comparator's `mcp serve` is recorded, through the probe harness, running each tool it lists other than Read: Agent, Bash, Glob, Grep, Edit, Write, NotebookEdit, WebFetch, ReportFindings, WebSearch, TaskStop, Skill, EnterWorktree, ExitWorktree, SendMessage, ListAgents, Workflow, CronCreate, CronDelete, CronList, ScheduleWakeup, Monitor and ToolSearch. The conditions are those of `tests/fixtures/protocols/mcp-serve-stdio.json`: a loopback mock Provider, a dummy key, no sign-in to any account, the refusing logger and a fresh profile that trusts the workspace. The harness writes the whole stdin of a case at once and closes it, so a case records what the comparator answers before it exits. A task's id is not known before the run, so TaskStop is recorded with an id no task has. The cases that start a shell (Bash, Monitor and any `run_in_background` call) are run outside the sandbox, as `TASK-HEADER.md` describes. WebFetch is recorded with the setting `skipWebFetchPreflight` set and a loopback address, as ADR 0042 compares it. Each tool is recorded with no allow rule. A tool whose answer in that run is a refusal for want of permission is recorded again with a rule in the workspace's local settings that allows the call. The workspace is seeded with the files each case needs, which the fixture lists. The edge cases below are recorded too. Each case runs twice in separate fresh profiles, and the two runs agree. Verify: manual: tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json holds one case per tool, and the pull request names the recording steps and the pinned comparator build.
- [ ] AC2 Given a `"tools/call"` of Glob or Grep after `initialize`, then the answer line equals the recording, with the substitutions of ADR 0037. Ripgrep's own lines in a Grep answer stay as the fixtures under `tests/fixtures/context/` keep them. Verify: a test at AS5 compares the fixture's Glob and Grep cases.
- [ ] AC3 Given a `"tools/call"` of Edit, Write or NotebookEdit, then the answer line and the workspace's files after exit equal the recording, with no allow rule and, where the fixture has the case, with a rule that allows the call (Ryuzi's local settings file, ADR 0005). Verify: a test at AS5 compares the fixture's cases for the three tools.
- [ ] AC4 Given a `"tools/call"` of Bash, Monitor or TaskStop, then the answer line, the workspace's files after exit and the processes left after exit equal the recording, with no allow rule and, where the fixture has the case, with a rule that allows the call. Verify: a test at AS5 compares the fixture's cases for the three tools.
- [ ] AC5 Given a `"tools/call"` of Agent or WebFetch (WebSearch is AC8), then the functional part of the answer line equals the recording, and the requests the mock Provider receives equal the recording in model, tool names, roles and `tool_result` contents. The prose of a request (a system prompt, a tool description, the summarizing instruction of WebFetch) is Ryuzi's own wording and is compared by the facts it carries (ADR 0025, ADR 0079). WebFetch sends no request to a domain-check service (ADR 0042). Verify: a test at AS5 compares the fixture's cases and the mock Provider's requests for the two tools.
- [ ] AC6 Given a `"tools/call"` of Skill or ToolSearch, then the answer line equals the recording where it holds names, ids, paths and counts, and carries the same facts where it holds a tool's description or guidance prose (ADR 0025, ADR 0079). Verify: a test at AS5 compares the fixture's Skill and ToolSearch cases.
- [ ] AC7 The ledger row of R36 in `ledger.md` lists the new tests as proof. Its gap names only the tools of AC1 that Ryuzi does not build yet, each with the ticket that builds it, and the cases the fixture lists as not recorded. Its ticket cell moves to `f11-peer-and-control-protocols/47`. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC8 Given a `"tools/call"` of WebSearch with a WebSearch allow rule and a loopback double of the search service at `RYUZI_EXA_URL` that returns the results of the recording's search, then the answer carries the same result text and the same public links as the recording, and the mock Provider receives no request for the search. Without a WebSearch allow rule, the call is refused and nothing is sent (ADR 0057, ADR 0053). Verify: a test at AS5 compares the result text and links of the fixture's WebSearch case, and checks the mock Provider's request log and the double's request log.
- [ ] AC9 Given a `"tools/call"` before `initialize`, or one whose arguments do not match the tool's input schema, then the answer line equals the recording. Verify: a test at AS5 compares the fixture's cases.

## Test seam

AS5 of the root spec: a second client drives `ryuzi mcp serve` over stdio, as `mcp_serve_stdio` does, with the mock Provider on loopback. `mcp_serve_stdio` is a guard and passes unchanged.

## Edge cases to pin

- A call of Bash, Edit or Write that no allow rule covers: `mcp serve` has nobody to ask.
- A `"tools/call"` sent before `initialize`, which the first recording does not cover.
- WebFetch with the address of a loopback port that nothing listens on, and WebSearch with no service answering.
- A call whose arguments do not match the tool's input schema.
- Work that a call leaves running in the background (Bash with `run_in_background`, Monitor, Agent) when stdin closes: the exit status and the processes left.

## Scope

Owns: mcp/serve-stdio.
Touches shared: the dispatch of the built-in tools (called, not changed), and the `"tools/list"` entries of the tools that now run.
Out of scope:
- Building the ten tools Ryuzi lacks: ReportFindings (f08-actions-and-tools/21), ListAgents and SendMessage (f12-background-and-delegated-work/09), EnterWorktree and ExitWorktree (f12-background-and-delegated-work/25), Workflow (f12-background-and-delegated-work/30), CronCreate, CronDelete and CronList (f12-background-and-delegated-work/33), and ScheduleWakeup (f12-background-and-delegated-work/34).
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
