---
id: f12-background-and-delegated-work/35
type: story
title: "--proactivity sets how much the Session acts alone"
status: ready-for-agent
blocked_by: []
covers: [R75]
areas: [proactivity]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: --proactivity sets how much the Session acts alone

## Outcome

R75 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: run print mode with --proactivity and read the main request.

## Why

The open work of R75. Spec: f12-background-and-delegated-work R75.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R75 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R75 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R75 holds in Ryuzi: `--proactivity <level>`, `CLAUDE_CODE_PROACTIVE` and `CLAUDE_CODE_DISABLE_PROACTIVITY` set how much the Session acts on its own between prompts. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R75 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: proactivity, and the state and proof of the ledger rows of R75.
Touches shared: none.
Out of scope: scheduled work (33, 34).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
