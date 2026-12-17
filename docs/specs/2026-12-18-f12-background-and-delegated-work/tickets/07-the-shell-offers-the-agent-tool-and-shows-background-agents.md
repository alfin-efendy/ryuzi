---
id: f12-background-and-delegated-work/07
type: story
title: "The shell offers the Agent tool and shows background agents"
status: ready-for-agent
blocked_by: [02]
covers: [R4, R5, R7]
areas: [tui-agent-rows]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The shell offers the Agent tool and shows background agents

## Outcome

R4, R5, R7 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: launch one and then two background agents in the shell and press Escape and Ctrl+C.

## Why

The open work of R4, R5, R7. Spec: f12-background-and-delegated-work R4, R5, R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R4, R5, R7 name (existing).
- `ledger rows R3, R6, R23 of the family are delivered` (from 02)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R4, R5, R7 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R4 holds in Ryuzi: On the interactive screen a background Agent call shows `Backgrounded agent (↓ to manage · ctrl+o to expand)`, the waiting line for unfinished agents and a completion row per agent. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/subagent-background-120x40.json; tests/fixtures/background/subagent-run-120x40.json`.
- [ ] AC2 R5 holds in Ryuzi: Several Agent calls in one reply launch together under one grouped row (`2 background agents launched (↓ to manage)`), and their completions reach the next request in order. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/subagents-parallel-120x40.json`.
- [ ] AC3 R7 holds in Ryuzi: Escape during a held sub-agent run interrupts the main request with the interruption marker, and the first Ctrl+C while background agents run stops them with `Background agents stopped`. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/subagent-escape-120x40.json`.
- [ ] AC4 The ledger rows of R4, R5, R7 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen.

## Scope

Owns: tui-agent-rows, and the state and proof of the ledger rows of R4, R5, R7.
Touches shared: none.
Out of scope: the keybinding actions (F02).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-background-120x40.json; tests/fixtures/background/subagent-run-120x40.json`, `tests/fixtures/background/subagents-parallel-120x40.json`, `tests/fixtures/background/subagent-escape-120x40.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
