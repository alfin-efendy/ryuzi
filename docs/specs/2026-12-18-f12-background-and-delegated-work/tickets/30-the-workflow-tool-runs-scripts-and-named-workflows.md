---
id: f12-background-and-delegated-work/30
type: story
title: "The Workflow tool runs scripts and named workflows"
status: ready-for-agent
blocked_by: []
covers: [R66]
areas: [workflow-tool]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: The Workflow tool runs scripts and named workflows

## Outcome

R66 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: call Workflow with a named workflow and with a script, and resume an earlier run.

## Why

The open work of R66. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R66 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R66 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R66 holds in Ryuzi: The Workflow tool runs a workflow script or a named workflow (`.claude/workflows/`), with arguments, a persisted script path and a resume from an earlier run, under the concurrency, stagger and Model variables. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R66 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: workflow-tool, and the state and proof of the ledger rows of R66.
Touches shared: none.
Out of scope: server-launched workflows (deferred).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
