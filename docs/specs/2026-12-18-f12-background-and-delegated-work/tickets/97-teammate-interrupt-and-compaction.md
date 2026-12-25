---
id: f12-background-and-delegated-work/97
type: story
title: "Interrupt a teammate's Turn and compact its history"
status: ready-for-agent
blocked_by: [96]
covers: [R62]
areas: [teammate-turns]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 97: Interrupt a teammate's Turn and compact its history

## Outcome

A person can stop a teammate's running Turn without ending the teammate, and a teammate with a long history goes on. Demo path: open the view of a working teammate, press Escape as the recording has it, and type a new instruction.

## Why

In a teammate's view no key stops its Turn, so the only stop ends the teammate. A teammate whose history fills its Model's window fails, and nothing compacts it. Spec: f12-background-and-delegated-work R62.

## Interfaces

Consumes (exists at this ticket's base):
- `a stopped teammate resumes on a message` (from 96).
Produces (exact, because later tickets and the ledger build on it):
- `a teammate's Turn can be interrupted and its history compacted`

## Acceptance criteria

- [ ] AC1 The reference is recorded: the keys in the view of a teammate while its Turn runs and while it waits between two tries of a request, what the lead is told, the next message to it, and a teammate whose history passes the limit between two Turns. Verify: a new recording `team-interrupt-120x40.json` in `tests/fixtures/background/`. A case the harness cannot reach is named in `coverage`.
- [ ] AC2 The recorded key stops the Turn of the viewed teammate alone. It stays in the team and takes the next message with its history. Verify: a test in `apps/cli/tests/terminal_teams.rs`.
- [ ] AC3 A message to a teammate that waits between two tries of a request ends the wait as recorded. Verify: an engine test on a controlled clock.
- [ ] AC4 A teammate's history is compacted between its Turns on the rule of the main conversation, and its next request holds the summary. Verify: an engine test with a small window.
- [ ] AC5 The ledger row of R62 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The engine's unit seam for teammates on a controlled clock, and conhost tests of `terminal_teams.rs` (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: teammate-turns.
Touches shared: the compaction of a conversation and the view of a teammate.
Out of scope: a teammate's tool rows, which other work records now; Ctrl+O on a message row, which belongs to those rows; compacting an ordinary sub-agent.

## Hints (may be stale)

- The function to change most is the teammate's Turn loop in `crates/ryuzi-engine/src/application/tools/team.rs`; the view's keys are in `conversation/teammates.rs` and `conversation/background.rs`.
- Source: chunk-azkw7jhh.js `dt` compacts the history; `retryWake` ends the wait.

## Open questions

None.
