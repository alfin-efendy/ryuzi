---
id: f12-background-and-delegated-work/94
type: story
title: "Let sub-agents send messages to each other and to the main conversation"
status: ready-for-agent
blocked_by: [56, 57]
covers: [R19]
areas: [agent-message-senders]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 94: Let sub-agents send messages to each other and to the main conversation

## Outcome

A sub-agent can send a message to the main conversation and to another sub-agent. Demo path: start two background sub-agents, tell one to send the other a word, and see that word in the other one's next request.

## Why

Ryuzi delivers messages of the main conversation alone. SendMessage of a sub-agent is refused, so two agents cannot coordinate. Spec: f12-background-and-delegated-work R19.

## Interfaces

Consumes (exists at this ticket's base):
- Messages to a running sub-agent (from 56) and the resume of an ended one (from 57).
Produces (exact, because later tickets and the ledger build on it):
- `a sub-agent's SendMessage reaches the main conversation and its other sub-agents`

## Acceptance criteria

- [ ] AC1 The reference is recorded in print mode: a sub-agent that sends to `main` while a Turn runs and while none does, to a running sibling, to an ended one, to its own child, to itself and to an unknown name. Verify: a new recording `sub-agent-messages-print.json` in `tests/fixtures/background/`.
- [ ] AC2 A message to `main` starts or joins a Turn as recorded, once, and names its sender. Verify: a test in `apps/cli/tests/print/messaging.rs` and one in the shell's unit seam.
- [ ] AC3 A message to a running sibling is in its next request once, framed as from another agent. An ended sibling is resumed or refused as recorded. Verify: a test for each in `messaging.rs`.
- [ ] AC4 A message carries no consent: the receiver's calls ask for the same permissions as before. Verify: a test where a message asks for a call that a rule asks about.
- [ ] AC5 Two sub-agents that answer each other without an end are bounded as the source bounds them. Where it has no bound, the report says so, and stopping one of them still ends the exchange. Verify: an engine test with two such sub-agents.
- [ ] AC6 The ledger row of R19 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The engine's unit seam for messages, the print Client and the shell's unit seam.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-message-senders.
Touches shared: the sub-agents' inboxes and the main conversation's notifications.
Out of scope: messages to other Sessions (95); teammates (96); observers, which have ObserverReport; approvals in messages.

## Hints (may be stale)

- The functions to change most are `send_message`, `deliver` and `refusal` in `crates/ryuzi-engine/src/application/tools/messaging.rs`.
- Source: chunk-nkgzbsyw.js delivers with `Message queued for the main conversation's next turn.` and in its case `agent-live`.

## Open questions

None.
