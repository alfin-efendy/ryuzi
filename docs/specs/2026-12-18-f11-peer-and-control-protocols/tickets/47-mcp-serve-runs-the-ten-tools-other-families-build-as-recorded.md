---
id: f11-peer-and-control-protocols/47
type: story
title: "mcp serve runs the ten tools other families build as recorded"
status: draft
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

A client of `ryuzi mcp serve` can call each of the ten listed tools that 46 leaves unrun, once Ryuzi builds it. Each call answers as the comparator's `mcp serve` answers it. Demo path: in a trusted workspace, pipe an `initialize`, a `notifications/initialized` and the `"tools/call"` of one of the ten tools that 46 records to `ryuzi mcp serve`, and compare the answer line with the recording.

## Why

46 records the comparator running all 23 tools other than Read, but makes Ryuzi run only the 13 that Ryuzi builds. Tickets of other families build the other ten: f08-actions-and-tools/21, and f12-background-and-delegated-work/09, 25, 30, 33 and 34. `blocked_by` names only tickets of this set, so this ticket stays draft until those six tickets are done. Spec: f11-peer-and-control-protocols R36, with ADR 0037.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/protocols/<mcp-serve-stdio-tool-calls>.json` (from 46)
- ReportFindings, built by f08-actions-and-tools/21 (another family's set).
- ListAgents and SendMessage, built by f12-background-and-delegated-work/09 (another family's set).
- EnterWorktree and ExitWorktree, built by f12-background-and-delegated-work/25 (another family's set).
- Workflow, built by f12-background-and-delegated-work/30 (another family's set).
- CronCreate, CronDelete and CronList, built by f12-background-and-delegated-work/33 (another family's set).
- ScheduleWakeup, built by f12-background-and-delegated-work/34 (another family's set).
Produces (exact): nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a `"tools/call"` of ReportFindings, then the answer line equals the recording, with the substitutions of ADR 0037. Verify: a test at AS5 compares the fixture's ReportFindings case.
- [ ] AC2 Given a `"tools/call"` of ListAgents or SendMessage, then the answer line equals the recording, and the mock Provider receives the requests the recording shows. Verify: a test at AS5 compares the fixture's cases and the mock Provider's requests for the two tools.
- [ ] AC3 Given a `"tools/call"` of EnterWorktree or ExitWorktree, then the answer line, the directory entries after exit and the permission outcome equal the recording. Verify: a test at AS5 compares the fixture's cases for the two tools.
- [ ] AC4 Given a `"tools/call"` of Workflow, then the answer line, the processes started and the permission outcome equal the recording. Verify: a test at AS5 compares the fixture's Workflow case.
- [ ] AC5 Given a `"tools/call"` of CronCreate, CronDelete or CronList, then the answer line and the directory entries after exit equal the recording. Verify: a test at AS5 compares the fixture's cases for the three tools.
- [ ] AC6 Given a `"tools/call"` of ScheduleWakeup, then the answer line equals the recording. Verify: a test at AS5 compares the fixture's ScheduleWakeup case.
- [ ] AC7 The ledger row of R36 in `ledger.md` has the state `delivered`, with the tests of 46 and of this ticket as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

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

- Waits for f08-actions-and-tools/21 and f12-background-and-delegated-work/09, 25, 30, 33 and 34 to be done. When they are, this ticket becomes `ready-for-agent`.
