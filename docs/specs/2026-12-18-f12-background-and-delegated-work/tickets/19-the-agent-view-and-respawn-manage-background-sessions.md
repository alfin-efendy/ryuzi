---
id: f12-background-and-delegated-work/19
type: story
title: "The agent view and respawn manage background Sessions"
status: ready-for-agent
blocked_by: [17]
covers: [R42, R48]
areas: [background-agent-view]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The agent view and respawn manage background Sessions

## Outcome

R42, R48 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: open agents on a terminal, dispatch a Session, and run respawn --all.

## Why

The open work of R42, R48. Spec: f12-background-and-delegated-work R42, R48.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R42, R48 name (existing).
- `ledger rows R41, R43, R45 of the family are delivered` (from 17)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R42, R48 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R42 holds in Ryuzi: `agents` on a terminal opens the agent view, which lists the Sessions and dispatches new ones with the settings, servers, permission mode, Model, effort and agent its options give. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R48 holds in Ryuzi: `respawn [id]` and `respawn --all` restart background Sessions so that they run the current version. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R42, R48 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: background-agent-view, and the state and proof of the ledger rows of R42, R48.
Touches shared: none.
Out of scope: the keybinding actions (F02).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
