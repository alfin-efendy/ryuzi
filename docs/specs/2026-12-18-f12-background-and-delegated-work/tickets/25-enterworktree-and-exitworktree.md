---
id: f12-background-and-delegated-work/25
type: story
title: "EnterWorktree and ExitWorktree"
status: ready-for-agent
blocked_by: [22]
covers: [R58]
areas: [worktree-tools]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: EnterWorktree and ExitWorktree

## Outcome

R58 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: call EnterWorktree, then ExitWorktree keeping and removing the worktree.

## Why

The open work of R58. Spec: f12-background-and-delegated-work R58.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R58 name (existing).
- `ledger rows R56, R59 of the family are delivered` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R58 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R58 holds in Ryuzi: The EnterWorktree tool creates a worktree or switches into an existing one, and ExitWorktree leaves it, keeping or removing it. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R58 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: worktree-tools, and the state and proof of the ledger rows of R58.
Touches shared: none.
Out of scope: the sub-agent worktree (26).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
