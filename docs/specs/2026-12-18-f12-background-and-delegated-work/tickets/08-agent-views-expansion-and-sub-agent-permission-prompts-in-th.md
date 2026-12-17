---
id: f12-background-and-delegated-work/08
type: story
title: "Agent views, expansion and sub-agent permission prompts in the shell"
status: ready-for-agent
blocked_by: [07]
covers: [R8, R9, R16]
areas: [tui-agent-views]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: Agent views, expansion and sub-agent permission prompts in the shell

## Outcome

R8, R9, R16 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: press Down to an agent, Enter to open its view, Ctrl+O on a call, and answer a sub-agent permission prompt.

## Why

The open work of R8, R9, R16. Spec: f12-background-and-delegated-work R8, R9, R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R8, R9, R16 name (existing).
- `ledger rows R4, R5, R7 of the family are delivered` (from 07)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R8, R9, R16 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R8 holds in Ryuzi: Down selects the main conversation and then each background agent; Enter on an agent opens its view with its prompt and a `Message @<type>…` composer, and Up, Left and Escape return as recorded. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/subagent-navigation-120x40.json`.
- [ ] AC2 R9 holds in Ryuzi: Ctrl+O expands a background Agent call to its prompt and Model and a second Ctrl+O collapses it again. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/subagent-detailed-transcript-120x40.json`.
- [ ] AC3 R16 holds in Ryuzi: A sub-agent's tool calls are judged by the Session's permission rules and permission mode, in print mode and on the interactive screen. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/subagent-bash-120x40.json`.
- [ ] AC4 The ledger rows of R8, R9, R16 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen.

## Scope

Owns: tui-agent-views, and the state and proof of the ledger rows of R8, R9, R16.
Touches shared: none.
Out of scope: the permission rules themselves (F09).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-navigation-120x40.json`, `tests/fixtures/background/subagent-detailed-transcript-120x40.json`, `tests/fixtures/background/subagent-bash-120x40.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
