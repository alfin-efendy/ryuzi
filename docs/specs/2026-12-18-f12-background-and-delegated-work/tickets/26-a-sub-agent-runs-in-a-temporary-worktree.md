---
id: f12-background-and-delegated-work/26
type: story
title: "A sub-agent runs in a temporary worktree"
status: ready-for-agent
blocked_by: [01, 22]
covers: [R61, R78]
areas: [agent-worktree]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: A sub-agent runs in a temporary worktree

## Outcome

R61 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: call Agent with isolation worktree and read the kept or removed worktree.

## Why

The open work of R61. Spec: f12-background-and-delegated-work R61, R78.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R61 name (existing).
- `ledger rows R1 of the family are delivered` (from 01)
- `ledger rows R56, R59 of the family are delivered` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R61 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R61 holds in Ryuzi: An Agent call with `isolation: "worktree"` runs the sub-agent in a temporary git worktree, kept when it changed something. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R61 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.
- [ ] AC3 R78: `/batch` researches and plans a large change, then runs it in parallel background agents that each open a pull request. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R78 names that test as its proof.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-worktree, and the state and proof of the ledger rows of R61.
Touches shared: none.
Out of scope: isolation remote (deferred).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
