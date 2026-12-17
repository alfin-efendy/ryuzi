---
id: f10-extensions-and-hooks/06
type: story
title: "PostToolUse updated output and PostToolBatch run"
status: ready-for-agent
blocked_by: []
covers: [R6, R7]
areas: [hooks/post-tool-use]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: PostToolUse updated output and PostToolBatch run

## Outcome

A PostToolUse hook replaces a tool result with `updatedToolOutput` or `updatedMCPToolOutput`, and PostToolBatch runs once after a batch of tool calls resolves. Demo path: print a turn with two tool calls and a PostToolBatch hook and read the hook log.

## Why

`updatedToolOutput` and `updatedMCPToolOutput` are not read, and nothing records PostToolBatch. Spec: f10-extensions-and-hooks R6, R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for PostToolBatch and the updated tool output of PostToolUse is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a PostToolUse hook that prints `updatedToolOutput`, then the next request carries the replaced result as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a PostToolUse hook that prints `updatedMCPToolOutput` for a tool server's call, then the same holds. Verify: a test at AS1 with the mock tool server.
- [ ] AC4 Given a reply with two tool calls, when the batch resolves, then PostToolBatch runs once with the recorded stdin. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger rows of R6, R7 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the hook's stdin and the next request.

## Scope

Owns: hooks/post-tool-use.
Touches shared: none.
Out of scope: `additionalContext` and block decisions, which are delivered.

## Open questions

None.
