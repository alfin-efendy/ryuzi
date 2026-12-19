---
id: f02-terminal-interaction/59
type: story
title: "Banner and step offers open the lesson tour after onboarding"
status: ready-for-agent
blocked_by: [24, 58]
covers: [R73]
areas: [screen/powerup]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 59: Banner and step offers open the lesson tour after onboarding

## Outcome

Demo path: Launch a previously accepted Workspace with `RYUZI_POWERUP_ONBOARDING` set to `banner`, open Ctrl+O, then relaunch with `step` and choose the tour.

## Why

The banner is hidden in the ordinary transcript and the step offer precedes the composer. Spec: f02-terminal-interaction R73.

## Interfaces

Consumes (exists at this ticket's base):
- Ctrl+O exposes hidden notices in the detailed transcript (from 24).
- The `/powerup` list and visible progress counts (from 58).
- Existing theme picker and security notes.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Replay `powerup-120x40.json` `launches` and `onboarding` with `RYUZI_POWERUP_ONBOARDING` (ADR 0004). For `banner` and `step` repeat the picker and security notes on each launch, including after skip. Other and unset values open the recorded composer. Verify: compare each first frame, interrupt and relaunch at AS2.
- [ ] AC2 For `banner`, show `1 more notice hidden (ctrl+o to expand)` on the composer and the offer on row 10 of the detailed transcript (`observed`). Verify: compare the banner launch before, between and after the two Ctrl+O presses.
- [ ] AC3 For `step`, match `Learn the moves 0/10`, `1. Take the tour` and `2. Skip for now` from `observed` with counts adjusted under D18. Take opens the lesson list. Skip and Esc from the list lead to the composer. Verify: compare both step branches, buffer changes and saved progress at AS2 and AS4.
- [ ] AC4 Update the proof and state of R73 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/powerup.
Touches shared: the shell frame and its input adapter.
Out of scope: lesson contents and ordinary first-run policy.

## Open questions

None.
