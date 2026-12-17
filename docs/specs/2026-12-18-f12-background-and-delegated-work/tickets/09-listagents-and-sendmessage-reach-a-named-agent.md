---
id: f12-background-and-delegated-work/09
type: story
title: "ListAgents and SendMessage reach a named agent"
status: ready-for-agent
blocked_by: [02]
covers: [R18, R19]
areas: [agent-messaging]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: ListAgents and SendMessage reach a named agent

## Outcome

R18, R19 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run /list-agents and send a message to a named background agent.

## Why

The open work of R18, R19. Spec: f12-background-and-delegated-work R18, R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R18, R19 name (existing).
- `ledger rows R3, R6, R23 of the family are delivered` (from 02)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R18, R19 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R18 holds in Ryuzi: The ListAgents tool and `/list-agents` list the sub-agents, teammates and other Sessions a message can reach, with their state; `CLAUDE_CODE_DISABLE_SUBAGENT_NAMES` turns sub-agent names off. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/list-agents-and-send-message-120x40.json`.
- [ ] AC2 R19 holds in Ryuzi: The SendMessage tool sends a message to a named sub-agent, a teammate or the main conversation, and an unreachable or malformed recipient gets the recorded result. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/list-agents-and-send-message-120x40.json`.
- [ ] AC3 The ledger rows of R18, R19 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen.

## Scope

Owns: agent-messaging, and the state and proof of the ledger rows of R18, R19.
Touches shared: none.
Out of scope: messages to another Session (10).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/list-agents-and-send-message-120x40.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
