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

`"tools/list"` offers 24 tools, but `"tools/call"` runs only Read and answers `Tool <name> not found` for the other 23. No recording shows the comparator running them (`tests/fixtures/protocols/mcp-serve-stdio.json`, "Not covered"). Spec: f11-peer-and-control-protocols R36, with ADR 0025 and ADR 0037.

## Interfaces

Consumes (exists at this ticket's base):
- The stdio MCP server of `ryuzi mcp serve` (from 30).
- The built-in tools that Ryuzi runs for a Provider, with their permission checks (existing).
- `tests/fixtures/protocols/mcp-serve-stdio.json` and its test `mcp_serve_stdio` (existing).
Produces (exact, because the ten tools Ryuzi does not build yet are compared against it once their tickets build them):
- `tests/fixtures/protocols/<mcp-serve-stdio-tool-calls>.json`: one case for each of the 23 tools other than Read. Each case holds the request lines, the answer lines, the requests the mock Provider received, stderr, the exit status, the processes started and the directory entries after exit.

## Acceptance criteria

- [ ] AC1 The comparator's `mcp serve` is recorded running each tool it lists other than Read: Agent, Bash, Glob, Grep, Edit, Write, NotebookEdit, WebFetch, ReportFindings, WebSearch, TaskStop, Skill, EnterWorktree, ExitWorktree, SendMessage, ListAgents, Workflow, CronCreate, CronDelete, CronList, ScheduleWakeup, Monitor and ToolSearch. The harness and its conditions are those of `tests/fixtures/protocols/mcp-serve-stdio.json`: a loopback mock Provider, a dummy key, no sign-in to any account, the refusing logger and a fresh profile that trusts the workspace. Each case runs twice in separate fresh profiles, and the two runs agree. The comparator runs isolated through the harness, against `tools/mock-provider` on a loopback address with a dummy key, so no account and no live Provider are used. The owner has allowed such runs. Verify: manual: `tests/fixtures/protocols/<mcp-serve-stdio-tool-calls>.json` holds one case per tool, and the pull request names the recording steps and the pinned comparator build.
- [ ] AC2 Given a `"tools/call"` of Glob or Grep after `initialize`, then the answer line equals the recording, with the substitutions of ADR 0037. Verify: a test at AS5 compares the fixture's Glob and Grep cases.
- [ ] AC3 Given a `"tools/call"` of Edit, Write or NotebookEdit, then the answer line, the workspace's files after exit and the permission outcome equal the recording. Verify: a test at AS5 compares the fixture's cases for the three tools.
- [ ] AC4 Given a `"tools/call"` of Bash, Monitor or TaskStop, then the answer line, the processes started and the permission outcome equal the recording. Verify: a test at AS5 compares the fixture's cases for the three tools.
- [ ] AC5 Given a `"tools/call"` of Agent, WebSearch or WebFetch, then the answer line equals the recording, and the mock Provider receives the requests the recording shows. Verify: a test at AS5 compares the fixture's cases and the mock Provider's requests for the three tools.
- [ ] AC6 Given a `"tools/call"` of Skill or ToolSearch, then the answer line equals the recording. Verify: a test at AS5 compares the fixture's Skill and ToolSearch cases.
- [ ] AC7 The ledger row of R36 in `ledger.md` lists the new tests as proof. Its gap names only the tools of AC1 that Ryuzi does not build yet, each with the ticket that builds it, and its ticket cell moves to `f11-peer-and-control-protocols/47`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a second client drives `ryuzi mcp serve` over stdio, as `mcp_serve_stdio` does, with the mock Provider on loopback. `mcp_serve_stdio` is a guard and passes unchanged.

## Edge cases to pin

- A call of Bash, Edit or Write that no allow rule covers: `mcp serve` has nobody to ask.
- A `"tools/call"` sent before `initialize`, which the first recording does not cover.
- WebFetch and WebSearch when nothing beyond loopback answers.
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
- `apps/cli/tests/common/mcp.rs::mcp_serve_stdio` shows how the fixture is driven and how `{ws}` is replaced.
- Ryuzi's tool definitions are `TOOLS` in `crates/ryuzi-engine/src/application/tools/specs.rs`. Agent, TaskStop, Monitor and ToolSearch are in their own modules under `crates/ryuzi-engine/src/application/tools/`.

## Open questions

None.
