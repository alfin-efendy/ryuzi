---
id: f10-extensions-and-hooks/11
type: story
title: "Interrupt, model switch, setup and elicitation hooks run"
status: ready-for-agent
blocked_by: []
covers: [R15, R16, R17, R18]
areas: [hooks/lifecycle-events]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: Interrupt, model switch, setup and elicitation hooks run

## Outcome

Interrupt runs when a turn is interrupted, PreModelSwitch and PostModelSwitch run around a model change, Setup runs the repository's setup hooks, and Elicitation and ElicitationResult run around a tool server's question. Demo path: switch the Model with `/model` and read the hook log.

## Why

Nothing records the six events and Ryuzi runs none of them. Spec: f10-extensions-and-hooks R15, R16, R17, R18.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for Interrupt, PreModelSwitch, PostModelSwitch, Setup, Elicitation and ElicitationResult is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an interrupted turn, then Interrupt runs with the recorded stdin. Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given a Model switch by `/model`, the picker or `set_model`, then PreModelSwitch runs before it and PostModelSwitch after it. Verify: a test per cause compares the fixture.
- [ ] AC4 Given init and maintenance, then Setup runs as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC5 Given a tool server that asks for input, then Elicitation and ElicitationResult run as recorded. Verify: a test at AS1 with the mock tool server.
- [ ] AC6 The ledger rows of R15, R16, R17, R18 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 for print runs and AS2 on conhost for the shell causes, as the root spec defines them.

## Scope

Owns: hooks/lifecycle-events.
Touches shared: none.
Out of scope: The Model switch, the interrupt and the tool server themselves (F04, F02, F11).

## Open questions

None.
