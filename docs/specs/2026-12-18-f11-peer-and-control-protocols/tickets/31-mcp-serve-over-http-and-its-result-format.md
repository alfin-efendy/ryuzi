---
id: f11-peer-and-control-protocols/31
type: story
title: "mcp serve over HTTP and its --result-format"
status: cancelled
blocked_by: [30]
covers: []
areas: [mcp/serve-http]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: mcp serve over HTTP and its --result-format

## Outcome

Cancelled on 2027-01-01: R37 is withdrawn (D13 of `../spec.md`), because the reference never offers these options. The number 31 stays with this file. The rest of this file is the text before the cancellation.

`mcp serve --transport http --port` serves the same over HTTP on loopback, and `--result-format` returns raw or rendered tool results. Demo path: start `mcp serve --transport http --port 28471` and post an `initialize`.

## Why

Nothing records `mcp serve` over HTTP or `--result-format`. Spec: f11-peer-and-control-protocols R37.

## Interfaces

Consumes (exists at this ticket's base):
- The stdio server of ticket 30 (`initialize`, `"tools/list"`, `"tools/call"`).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp serve --transport http --port` and `--result-format` with each value is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the HTTP transport and a port, then the server listens on loopback and answers as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given each `--result-format` value, then a tool result is raw or rendered as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC4 The ledger row of R37 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. The server binds to loopback only.

## Scope

Owns: mcp/serve-http.
Touches shared: none.
Out of scope: `--session-tunnel` (deferred).

## Open questions

None.
