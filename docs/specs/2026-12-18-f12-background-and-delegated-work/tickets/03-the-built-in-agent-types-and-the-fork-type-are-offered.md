---
id: f12-background-and-delegated-work/03
type: story
title: "The built-in agent types and the fork type are offered"
status: ready-for-agent
blocked_by: [01]
covers: [R10, R11]
areas: [agent-types]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The built-in agent types and the fork type are offered

## Outcome

R10, R11 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: list the offered agent types in the environment text and call subagent_type fork.

## Why

The open work of R10, R11. Spec: f12-background-and-delegated-work R10, R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R10, R11 name (existing).
- `ledger rows R1 of the family are delivered` (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R10, R11 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R10 holds in Ryuzi: The built-in agent types `general-purpose`, `Explore`, `Plan`, `statusline-setup` and `claude-code-guide` are offered and listed in the environment; `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS` removes Explore and Plan, and `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` removes every built-in type in a non-interactive Session. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against the recorded fixtures of the row.
- [ ] AC2 R11 holds in Ryuzi: `subagent_type: "fork"` starts a sub-agent that inherits the conversation and the parent's Model and effort, switched by `CLAUDE_CODE_FORK_SUBAGENT`. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R10, R11 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-types, and the state and proof of the ledger rows of R10, R11.
Touches shared: none.
Out of scope: reading agent files (F10).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
