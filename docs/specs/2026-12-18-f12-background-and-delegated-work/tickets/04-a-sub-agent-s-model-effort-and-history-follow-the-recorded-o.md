---
id: f12-background-and-delegated-work/04
type: story
title: "A sub-agent's Model, effort and history follow the recorded order"
status: ready-for-agent
blocked_by: [01]
covers: [R12, R24]
areas: [agent-model]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: A sub-agent's Model, effort and history follow the recorded order

## Outcome

R12, R24 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: set CLAUDE_CODE_SUBAGENT_MODEL and read the Model of the sub-agent request.

## Why

The open work of R12, R24. Spec: f12-background-and-delegated-work R12, R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R12, R24 name (existing).
- `ledger rows R1 of the family are delivered` (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R12, R24 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R12 holds in Ryuzi: A sub-agent's Model and effort come from the call's `model` and `effort`, the agent definition, or the sub-agent variables (`CLAUDE_CODE_SUBAGENT_MODEL`, `CLAUDE_CODE_SUBAGENT_MODEL_FORCE`, `CLAUDE_CODE_SUBAGENT_NO_SMALL_MODELS`, `CLAUDE_CODE_SUBAGENT_EFFORT`), in the recorded order. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R24 holds in Ryuzi: `CLAUDE_CODE_SUBAGENT_CONFIG_WARNING` and `CLAUDE_CODE_SUBAGENT_HISTORY` change the warning about a sub-agent's configuration and the history a sub-agent receives. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R12, R24 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-model, and the state and proof of the ledger rows of R12, R24.
Touches shared: none.
Out of scope: the Provider mapping of Model names (F04).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
