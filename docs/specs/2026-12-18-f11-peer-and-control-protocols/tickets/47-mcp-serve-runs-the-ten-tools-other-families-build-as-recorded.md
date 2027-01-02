---
id: f11-peer-and-control-protocols/47
type: story
title: "mcp serve runs the ten tools other families build as recorded"
status: ready-for-agent
blocked_by: [46]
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

# 47: mcp serve runs the ten tools other families build as recorded

## Outcome

A client of `ryuzi mcp serve` can call each of the ten listed tools that 46 leaves unrun. Each call answers as the comparator's `mcp serve` answers it. Demo path: in a trusted workspace, pipe an `initialize`, a `notifications/initialized` and the `"tools/call"` of one of the ten tools that 46 records to `ryuzi mcp serve`, and compare the answer line with the recording.

## Why

46 records the comparator running all 23 tools other than Read and makes Ryuzi run 13 of them. Nine of the other ten exist in Ryuzi by now (f12-background-and-delegated-work/09, 25, 30, 33 and 34 are done). Only ReportFindings is not built yet (f08-actions-and-tools/21). The nine do not wait for it: AC1 says what holds until then. Spec: f11-peer-and-control-protocols R36, with ADR 0037, ADR 0025 and ADR 0079.

A test of this ticket compares an answer's functional part verbatim (tool names, keys, ids, paths and counts) and the longer prose in it by the facts it carries, because that prose is Ryuzi's own wording (ADR 0025, ADR 0079). The same holds for the prose of the mock Provider's requests. The fixture of 46 lists under `notRecorded` a case the harness could not run. This ticket has no test for such a case, and the gap of R36 keeps it.

## Interfaces

Consumes (exists at this ticket's base):
- tests/fixtures/protocols/mcp-serve-stdio-tool-calls.json (from 46)
- `the check of a client's call`: one function that every `"tools/call"` passes before its tool runs. A deny rule refuses the call (from 46, ADR 0112).
- ReportFindings, if f08-actions-and-tools/21 (another family's set) is done.
- ListAgents and SendMessage, built by f12-background-and-delegated-work/09 (another family's set).
- EnterWorktree and ExitWorktree, built by f12-background-and-delegated-work/25 (another family's set).
- Workflow, built by f12-background-and-delegated-work/30 (another family's set).
- CronCreate, CronDelete and CronList, built by f12-background-and-delegated-work/33 (another family's set).
- ScheduleWakeup, built by f12-background-and-delegated-work/34 (another family's set).
Produces (exact): nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a `"tools/call"` of ReportFindings when f08-actions-and-tools/21 is done, then the answer line equals the recording, with the substitutions of ADR 0037. When it is not done, the call is answered as today and the gap of R36 names the tool with f08-actions-and-tools/21. Verify: a test at AS5 compares the fixture's ReportFindings case, or the ledger row is read.
- [ ] AC2 Given a `"tools/call"` of ListAgents or SendMessage, then the answer line equals the recording, and the requests the mock Provider receives equal the recording in model, tool names, roles and `tool_result` contents. Verify: a test at AS5 compares the fixture's cases and the mock Provider's requests for the two tools.
- [ ] AC3 Given a `"tools/call"` of EnterWorktree or ExitWorktree, then the answer line and the directory entries after exit equal the recording, under the allow rules the recording used. Verify: a test at AS5 compares the fixture's cases for the two tools.
- [ ] AC4 Given a `"tools/call"` of Workflow, then the answer line and the processes left after exit equal the recording, under the allow rules the recording used. Verify: a test at AS5 compares the fixture's Workflow case.
- [ ] AC5 Given a `"tools/call"` of CronCreate, CronDelete or CronList, then the answer line and the directory entries after exit equal the recording. Verify: a test at AS5 compares the fixture's cases for the three tools.
- [ ] AC6 Given a `"tools/call"` of ScheduleWakeup, then the answer line equals the recording. Verify: a test at AS5 compares the fixture's ScheduleWakeup case.
- [ ] AC7 The ledger row of R36 in `ledger.md` names the tests of 46 and of this ticket as proof. Its gap names no tool, except ReportFindings under AC1, a case that the fixture of 46 lists under `notRecorded`, and what ticket 62 builds. Without any of them the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC8 Given a deny rule that names one of these tools, when a client calls it, then nothing runs and the answer is a result with `isError` true, as 46 answers a refused call (ADR 0112). Verify: a test at AS5 with a deny rule for EnterWorktree and one for CronCreate.

## Test seam

AS5 of the root spec: a second client drives `ryuzi mcp serve` over stdio, with the mock Provider on loopback, as the tests of 46 do. `mcp_serve_stdio` and the tests of 46 are guards and pass unchanged.

## Edge cases to pin

- A call of EnterWorktree in a workspace that is not a Git repository.
- Work that Workflow or SendMessage leaves running when stdin closes: the exit status and the processes left.
- A Cron job that is still scheduled when stdin closes.

## Scope

Owns: mcp/serve-stdio.
Touches shared: the dispatch of the built-in tools (called, not changed), and the `"tools/list"` entries of the tools that now run.
Out of scope:
- Building the ten tools: the tickets of F08 and F12 named in Why.
- Recording the comparator again: 46 records all 23 tools.
- HTTP and `--result-format` (31).

## Hints (may be stale)

- `apps/cli/src/adapters/input/cli/mcp.rs`, module `serve`: the dispatch that 46 extends to the 13 tools Ryuzi builds.
- Ryuzi's tool definitions are `TOOLS` in `crates/ryuzi-engine/src/application/tools/specs.rs`.

## Open questions

None.
