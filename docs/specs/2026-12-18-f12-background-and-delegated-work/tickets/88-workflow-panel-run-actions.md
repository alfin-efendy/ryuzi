---
id: f12-background-and-delegated-work/88
type: story
title: "Stop, pause and save a run from the workflow panel"
status: ready-for-agent
blocked_by: [32, 73]
covers: [R71]
areas: [workflow-panel-runs]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 88: Stop, pause and save a run from the workflow panel

## Outcome

`/workflows` lets a person stop, pause and save a run. Demo path: open `/workflows` while a run works, press `p` and see it wait, let it go on, then press `s` and find its script saved.

## Why

Ryuzi's panel shows runs and has no action. The recorded footer offers three on a run. Spec: f12-background-and-delegated-work R71.

## Interfaces

Consumes (exists at this ticket's base):
- The panel with its list and its view of a run (from 32).
- The stop of a run from its row under the composer (from 73).
Produces (exact, because later tickets and the ledger build on it):
- `the workflow panel stops, pauses and saves a run`

## Acceptance criteria

- [ ] AC1 The actions are recorded, since `workflow-browser-120x40.json` shows only the footer: `x`, `p` and `s` in the list and inside a run, on a running and on an ended run, with every question, name field, notice and changed footer, the requests that a paused run still sends, and the place and content of a saved script. Verify: a new recording `workflow-panel-actions-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 `x` stops the run and its agents with the stop of TaskStop. Verify: a unit test beside `workflow_browser.rs`.
- [ ] AC3 `p` holds the run and lets it go on as AC1 recorded, and a held run still stops with `x`. Verify: an engine test that counts the requests of a run held between two agents.
- [ ] AC4 `s` saves the script where AC1 recorded it, in `.ryuzi`, and a saved script runs by its name. An existing file of that name is replaced only as recorded. Verify: a test in `apps/cli/tests/terminal_workflow.rs`.
- [ ] AC5 The footer names an action when it works on the selected row, as the recordings show. Verify: the replay of `workflow-browser-120x40.json` with its footers unmasked for these three.
- [ ] AC6 The ledger row of R71 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam, and the engine's workflow runtime on the offline Provider.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: workflow-panel-runs.
Touches shared: the workflow runtime's control of a run.
Out of scope: the actions on one agent (89); the keys j, k and Space (F02); saving to a plugin (F10).

## Hints (may be stale)

- The function to change most is `Browser::key` in `apps/cli/src/adapters/input/tui/conversation/workflow_browser.rs`.
- The recorded footer inside a run is `↑/↓ to navigate · x to stop · r to restart · p to pause · f to filter · s to save · Enter to view · Esc to go back`.

## Open questions

None.
