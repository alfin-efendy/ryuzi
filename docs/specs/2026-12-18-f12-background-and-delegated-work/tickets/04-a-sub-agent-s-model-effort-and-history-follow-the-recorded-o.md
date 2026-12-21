---
id: f12-background-and-delegated-work/04
type: story
title: "A sub-agent's Model, effort and history follow the recorded order"
status: ready-for-agent
blocked_by: [01, 05]
covers: [R12, R24]
areas: [agent-model]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: A sub-agent's Model, effort and history follow the recorded order

## Outcome

A sub-agent runs on the Model and effort that the reference's order gives: the call's `model` and `effort`, the agent definition's, or the sub-agent variables. The agent view shows or hides the history row as the history variable says. Demo path: set `RYUZI_SUBAGENT_MODEL` and read the Model of the sub-agent's request in print mode.

## Why

The open work of R12 and, for the history variable, R24. Spec: f12-background-and-delegated-work R12, R24.

## Interfaces

Consumes (exists at this ticket's base):
- The Session's Model resolver, which `--model` uses for an alias or a full Model ID (ADR 0036, F04), and the sub-agent that runs on its parent's Model today (existing).
- The sub-agent view of the shell with its `› From main` row (existing; the tests of ledger row R8 name it).
- The legacy dependency label `ledger rows R1 of the family are delivered` (from 01)
- `--agents` definitions with a `model` or an `effort` member keep both members (from 05)
Produces (exact, because later tickets and the ledger build on it):
- `RYUZI_SUBAGENT_MODEL`, `RYUZI_SUBAGENT_MODEL_FORCE`, `RYUZI_SUBAGENT_NO_SMALL_MODELS`, `RYUZI_SUBAGENT_EFFORT` and `RYUZI_SUBAGENT_HISTORY` are read from the environment (the reference's `CLAUDE_CODE_SUBAGENT_` names, renamed by ADR 0004)
- `sub-agent Model and effort resolution from call, definition and environment`
- The legacy dependency label `ledger rows R12, R24 of the family are delivered` applies only to proven cases. R24 stays partial.

## Acceptance criteria

- [ ] AC1 Given a print-mode run on the mock Provider and a scripted Agent call, then the sub-agent's request names the Model that the new recording shows for each of these cases: the call's `model` alone, the `--agents` definition's `model` alone, `RYUZI_SUBAGENT_MODEL` alone, the call with the definition, the call with the variable, the definition with the variable, all three, and each of these again with `RYUZI_SUBAGENT_MODEL_FORCE` set. The call's `model` is one of the aliases `sonnet`, `opus`, `haiku` and `fable` and goes through the Session's Model resolver, as `--model` does (ADR 0036). The definition and the variable hold an alias or a full Model ID. Today every sub-agent runs on its parent's Model. Verify: an AS3 test with the mock Provider against a new recording of the reference under `tests/fixtures/background/` that this ticket adds, taken with the `CLAUDE_CODE_SUBAGENT_` variables (ADR 0004: the recording sets the reference's names, Ryuzi's test sets Ryuzi's).
- [ ] AC2 Given the same kind of run, then the sub-agent's request carries the effort that the new recording shows for each of these cases: the call's `effort` alone, the definition's `effort` alone, `RYUZI_SUBAGENT_EFFORT` alone, and their combinations. Verify: an AS3 test with the mock Provider against the same new recording.
- [ ] AC3 Given `RYUZI_SUBAGENT_MODEL_FORCE` set, then the Agent tool's schema in request 1 has no `model` property. Given `RYUZI_SUBAGENT_NO_SMALL_MODELS` set, then the `model` enum has no `sonnet` and no `haiku`, and a call that names one of them runs on a larger Model, as the recording shows. Verify: an AS3 test with the mock Provider against a new recording of the offer and of the call under each variable.
- [ ] AC4 Given the shell, a background sub-agent and `RYUZI_SUBAGENT_HISTORY` set to `0`, then Down and Enter open the sub-agent's view without the row `› From main` and without the history that goes with it, as a new recording shows. Without the variable the view keeps the row, as the second launch’s `after-enter` screen in `subagent-navigation-120x40.json` records. Verify: an AS2 test on conhost (ADR 0001) against a new recording taken with `CLAUDE_CODE_SUBAGENT_HISTORY` set to `0`.
- [ ] AC5 The ledger rows of R12 and R24 name their new proof and carry the state that the root spec's rules give. The row of R24 stays `partial` and names `CLAUDE_CODE_SUBAGENT_CONFIG_WARNING` in its gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

The family spec's Testing decisions: an AS3 test with the mock Provider for AC1 to AC3, and an AS2 test on conhost for AC4.

Guard, true before this ticket: the sub-agent request keeps the parent's Model when no source names another.

## Edge cases to pin

- A call with `model` set to an alias that the Session's Model resolver cannot resolve gets the answer that `--model` gets for an unknown Model (F04, R22).

## Scope

Owns: agent-model, and the state and proof of the ledger rows of R12 and R24.
Touches shared: the Agent tool's code in the engine, after 01 and 05.
Out of scope: the mapping of aliases to a Provider's Models (F04, R22 and R26). The `model` and `effort` members of an agent file stay ignored, as ADR 0066 decides. `CLAUDE_CODE_SUBAGENT_CONFIG_WARNING` waits for the family spec: the reference shows its notice only on three named Models and runs a classifier request first (`chunk-7efwbsvy.js`, `O9t`), and no spec text says which Models count in Ryuzi.

## Hints (may be stale)

- Fixtures of these rows: none yet for the Model and effort cases; the ticket records the reference first. `tests/fixtures/background/subagent-navigation-120x40.json` shows the view with the row.
- The reference's schema under the variables: `chunk-g998fret.js` (`ln`, `Rr`); the effort variable: `chunk-qxrdpacm.js` (`Lia`); the history variable: `chunk-d6s07s7y.js` (`cUt`, `zG`).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
