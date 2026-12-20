---
id: f02-terminal-interaction/60
type: story
title: "Repeating the stop chord stops running background work"
status: ready-for-agent
blocked_by: [03]
covers: [R57]
areas: [input/kill-agents]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 60: Repeating the stop chord stops running background work

## Outcome

Demo path: Hold a background Task and press Ctrl+X Ctrl+K twice. Compare the confirmation and final stop notice.

## Why

The no-work branch leaves the chord ineffective while background work runs. Spec: f02-terminal-interaction R57.

## Interfaces

Consumes (exists at this ticket's base):
- `chat:killAgents` bound to `ctrl+x ctrl+k` (from 03).
- The existing F12 R7 stop path and notice, agent panel and background shell Task.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `kill-agents-120x40.json` through the stock harness. Hold a sub-agent at the mock Provider as in `tests/fixtures/background/subagent-background-120x40.json` and separately a background shell as in `shell-no-output-and-stop-120x40.json`. Use the stock shell-case procedure. Capture one chord, expiry, a second chord inside and outside the window and no work. Keep notice text, times, Task state and final rows. Include a Task finishing between presses. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 The first chord leaves the Task running and asks for another press. Match the full confirmation and compact hint (chunk-7efwbsvy.js `kill-agents-confirm`). A late press arms again. Verify: compare AC1 and clock tests around `Prt` (3000 ms, inclusive for the second press).
- [ ] AC3 On confirmation clear the prompt and stop the recorded work through the F12 R7 path. Match the stop notice and resulting Task state for each kind. Verify: compare AS2 and Task events, including a Task that finishes between presses. Keep the no-work response from 03.
- [ ] AC4 Update the proof and state of R57 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: input/kill-agents.
Touches shared: the shell frame and its input adapter.
Out of scope: changing the key binding, Ctrl+C or the agents view.

## Open questions

None.
