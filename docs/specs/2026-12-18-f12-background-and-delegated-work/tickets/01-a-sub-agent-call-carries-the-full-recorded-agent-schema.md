---
id: f12-background-and-delegated-work/01
type: story
title: "A sub-agent call carries the full recorded Agent schema"
status: ready-for-agent
blocked_by: []
covers: [R1]
areas: [agent-tool-schema]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 01: A sub-agent call carries the full recorded Agent schema

## Outcome

R1 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: run a print-mode Turn on the mock Provider and read the Agent tool in the first request.

## Why

The open work of R1. Spec: f12-background-and-delegated-work R1.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R1 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R1 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R1 holds in Ryuzi: The Agent tool is offered with its recorded description and input schema (`description`, `prompt`, `subagent_type`, `model`, `effort`, `run_in_background`, `name`, `team_name`, `mode`, `isolation`, `cwd`), and a call with `cwd` runs the sub-agent in that directory. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against `tests/fixtures/background/subagent-offer-print.json`.
- [ ] AC2 The ledger rows of R1 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-tool-schema, and the state and proof of the ledger rows of R1.
Touches shared: none.
Out of scope: running the new properties (they belong to the tickets that name them).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-offer-print.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
