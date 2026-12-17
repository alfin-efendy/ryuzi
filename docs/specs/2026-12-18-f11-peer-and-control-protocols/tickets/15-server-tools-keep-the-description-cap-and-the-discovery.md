---
id: f11-peer-and-control-protocols/15
type: story
title: "Server tools keep the description cap and the discovery variables"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [mcp/tool-offer]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Server tools keep the description cap and the discovery variables

## Outcome

A server's tools are offered as `mcp__<server>__<tool>` with the description length cap and the discovery variables, and a name collision no longer refuses the server. Demo path: connect two peers whose tool names collide and read the offered tools.

## Why

There is no description length cap and none of the discovery variables, and Ryuzi refuses a server whose tool names would collide (`tests/common/mcp.rs::collision_on_stderr`), which the reference does not do. Spec: f11-peer-and-control-protocols R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a long tool description, a name collision between two servers, and each discovery variable is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a description above the cap, then the offered description is cut as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given two servers whose tool names collide, then both start and the offered names are those of the recording. Verify: a test at AS5 compares the fixture.
- [ ] AC4 The test `tests/common/mcp.rs::collision_on_stderr` is replaced by the case above. Verify: the test is gone and `cargo test --test mcp` passes.
- [ ] AC5 The ledger row of R17 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes.

## Scope

Owns: mcp/tool-offer.
Touches shared: none.
Out of scope: the tool search tool itself (F08).

## Open questions

None.
