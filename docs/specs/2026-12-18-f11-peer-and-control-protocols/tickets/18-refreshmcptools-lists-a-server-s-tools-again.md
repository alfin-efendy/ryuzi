---
id: f11-peer-and-control-protocols/18
type: story
title: "RefreshMcpTools lists a server's tools again"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [mcp/refresh-tool]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: RefreshMcpTools lists a server's tools again

## Outcome

When `RYUZI_ENABLE_REFRESH_MCP_TOOLS` is set, RefreshMcpTools lists the tools of one or every connected server again and reports what changed. Demo path: change a peer's tools without a notification, call the tool and read its report.

## Why

Nothing records RefreshMcpTools, and Ryuzi does not have it. The reference offers the tool only when `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` is set (`chunk-706v46py.js`). Spec: f11-peer-and-control-protocols R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for RefreshMcpTools is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The recording sets `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS`. The cases are (a) the variable off and on, with the tools offered and `init.tools`; (b) one server refreshed, with and without `server`, after the peer's tools changed without a `notifications/tools/list_changed`, with the report and the next request's tools; (c) a server that is not connected, a refresh that fails, a `server` that does not exist, and a run with no server. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `RYUZI_ENABLE_REFRESH_MCP_TOOLS` is unset, or only `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` is set, then the tool is not offered, as recorded in (a). Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given the variable is set and a peer whose tools changed, then the tool lists again for the named server or for all, its report has the keys and values of recording (b) (`server`, `status`, `toolCount`, `added`, `removed`, `error`), and the added tools reach the Model as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the cases of (c), then the result is the recorded text or report. Verify: a test at AS5 compares the fixture.
- [ ] AC5 The ledger row of R20 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes. The tool's description is Ryuzi's own wording (ADR 0025): its name `RefreshMcpTools`, its input key `server` (optional, a string) and the keys and values of its report are compared, and the short result texts are compared verbatim. `tools/mcp-peer` in HTTP mode changes its tools after a chosen call (`--list-changed-at` with `--tools-after-change`) and sends `notifications/tools/list_changed`, which the reference follows also from a server that did not declare it (2.1.346, ticket 49). With `--no-get-stream` no stream is open, so the notification reaches nobody, which fits this ticket.

## Scope

Owns: mcp/refresh-tool.
Touches shared: none.
Out of scope: `notifications/tools/list_changed` (49, R13).

## Hints (may be stale)

- The reference defines the tool and its report in `chunk-706v46py.js`, near `searchHint:"refresh or re-sync tool lists from connected MCP servers"`. The recording decides when it is enabled.

## Open questions

None.
