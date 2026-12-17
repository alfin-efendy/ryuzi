---
id: f12-background-and-delegated-work/24
type: story
title: "--tmux and the tmux hints"
status: ready-for-agent
blocked_by: [16, 22]
covers: [R53, R57]
areas: [background-tmux]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: --tmux and the tmux hints

## Outcome

R53, R57 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run --bg --tmux -w and read the tmux session and the detach hint.

## Why

The open work of R53, R57. Spec: f12-background-and-delegated-work R53, R57.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R53, R57 name (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
- `ledger rows R56, R59 of the family are delivered` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R53, R57 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R53 holds in Ryuzi: A background Session started in tmux shows its tmux session and how to detach, from `CLAUDE_CODE_TMUX_SESSION`, `CLAUDE_CODE_TMUX_PREFIX` and `CLAUDE_CODE_TMUX_PREFIX_CONFLICTS`. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R57 holds in Ryuzi: `--tmux` creates a tmux session (or iTerm2 panes) for the worktree that `--worktree` made. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R53, R57 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: background-tmux, and the state and proof of the ledger rows of R53, R57.
Touches shared: none.
Out of scope: the teammate panes (27).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
