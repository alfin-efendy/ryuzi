---
id: f11-peer-and-control-protocols/14
type: story
title: "A large or image tool result is saved and named"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [mcp/results]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: A large or image tool result is saved and named

## Outcome

A large tool result is saved to a file with a preview within the output-token limit, and an image result is saved and named. Demo path: call a peer tool that returns a large text and an image and read the next request.

## Why

Ryuzi saves neither a large nor an image result. Spec: f11-peer-and-control-protocols R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a result above the limit, then it is saved to a file and the Model gets the preview and the file's name, as `fixtures/protocols/mcp-large-result-print.json` records. Verify: a test at AS5 compares the fixture.
- [ ] AC2 Given an image result, then it is saved and named as `fixtures/protocols/mcp-image-result-print.json` records. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given `MAX_MCP_OUTPUT_TOKENS`, then it moves the limit as the reference does. Verify: a test at AS5.
- [ ] AC4 The ledger row of R16 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/results.
Touches shared: none.
Out of scope: how a result is drawn on the screen (F02).

## Open questions

None.
