---
id: f12-background-and-delegated-work/20
type: story
title: "/background, /stop and /daemon in the shell"
status: ready-for-agent
blocked_by: [16]
covers: [R49, R50, R51]
areas: [background-slash]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: /background, /stop and /daemon in the shell

## Outcome

R49, R50, R51 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run /background with a prompt, /stop in a background Session, and /daemon.

## Why

The open work of R49, R50, R51. Spec: f12-background-and-delegated-work R49, R50, R51.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R49, R50, R51 name (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R49, R50, R51 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R49 holds in Ryuzi: `/background` (alias `/bg`) sends the current Session to the background and frees the terminal, with an optional prompt. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R50 holds in Ryuzi: `/stop` in a background Session stops it and keeps its transcript and worktree. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 R51 holds in Ryuzi: `/daemon` manages the background service and its scheduled routines. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC4 The ledger rows of R49, R50, R51 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen.

## Scope

Owns: background-slash, and the state and proof of the ledger rows of R49, R50, R51.
Touches shared: none.
Out of scope: cloud routines (F14).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
