---
id: f12-background-and-delegated-work/06
type: story
title: "A background sub-agent hands back its report and reports progress"
status: ready-for-agent
blocked_by: [02]
covers: [R17, R22]
areas: [agent-handback]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: A background sub-agent hands back its report and reports progress

## Outcome

R17, R22 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run a background sub-agent and read its SubagentHandback result and a progress summary.

## Why

The open work of R17, R22. Spec: f12-background-and-delegated-work R17, R22.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R17, R22 name (existing).
- `ledger rows R3, R6, R23 of the family are delivered` (from 02)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R17, R22 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R17 holds in Ryuzi: A sub-agent delivers its final report through the SubagentHandback tool unless `CLAUDE_CODE_DISABLE_SUBAGENT_HANDBACK` is set. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R22 holds in Ryuzi: Background sub-agents report progress summaries, switched by `CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES` and `CLAUDE_CODE_DISABLE_AGENT_PROGRESS_SUMMARIES`. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R17, R22 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-handback, and the state and proof of the ledger rows of R17, R22.
Touches shared: none.
Out of scope: the record shapes (F01).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
