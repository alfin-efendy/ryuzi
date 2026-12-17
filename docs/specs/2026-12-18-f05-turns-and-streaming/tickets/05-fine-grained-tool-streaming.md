---
id: f05-turns-and-streaming/05
type: story
title: "CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING sets how tool input streams"
status: ready-for-agent
blocked_by: []
covers: [R6]
areas: [turn/tool-input-streaming]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING sets how tool input streams

## Outcome

The variable sets how a reply's tool-use input streams, as the reference does. Demo path: run a print Turn with a tool-use reply, with and without the variable, and read the requests the mock Provider received.

## Why

Ryuzi does not read the variable, and nothing records its effect. Spec: f05-turns-and-streaming R6.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a tool-use reply with `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` set to each value, with the request that each sends and the records that each writes is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded value of the variable, when a print Turn replies with a tool-use block, then the request and the stream-json records equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 The ledger row of R6 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/tool-input-streaming.
Touches shared: the request builder (one beta field).
Out of scope: running the tool and its permission prompt (F08).

## Hints (may be stale)

The reference lists the variable in chunk-gw03y702.js.

## Open questions

None.
