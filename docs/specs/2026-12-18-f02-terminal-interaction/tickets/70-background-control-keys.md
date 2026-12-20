---
id: f02-terminal-interaction/70
type: task
title: "Record the stop chord during a Turn and the background exit hint"
status: ready-for-agent
blocked_by: [60, 68]
covers: [R57, R59]
areas: [input/background-controls]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 70: Record the stop chord during a Turn and the background exit hint

## Outcome

Replay the background Task controls during a Turn and at exit. The tests distinguish a running agent from a foreground Turn and a delayed draw from a pending hint.

## Why

The idle stop cases leave the busy handler untested. One fullscreen exit sample still shows a hint after the source timer expires. Spec: f02-terminal-interaction R57, R59.

## Interfaces

Consumes (exists at this ticket's base):
- The idle stop chord replay and F12 R7 stop path (from 60).
- The recorded background exit controls and the dialog timer (from 68).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `background-controls-120x40.json` with the stock harness. Use the Task setups in `kill-agents-120x40.json` (`cases.agent` and `cases.shell`). Capture both series below, with separate launch ids. Verify: inspect input times, frames, mock requests and Task events for every launch.
- [ ] AC2 Hold a foreground Turn at the mock Provider with a running background agent, then repeat without the agent. Try Ctrl+X Ctrl+K once, twice inside the window and again after expiry in fresh trials. Keep the draft, notices, agent status and whether the Turn completes when released. Change the tests to match the recording or fix the difference. Verify: compare AS2 and dispatch with AC1 and the idle controls. Check the inclusive 3000 ms boundary by read time (`chunk-7efwbsvy.js`, `Prt` and `kill-agents-confirm`).
- [ ] AC3 Repeat `exit-fullscreen` from `dialog-cancellation-120x40.json` in several fresh launches with a background shell. Repeat `exit-classic` as a control. At the exit dialog press Ctrl+C once. Capture the guide, hint, frames either side of 800 ms, around 1332 ms and later while idle, then the next input and resulting screen. Keep raw byte offsets and elapsed times per frame. Verify: compare every run with 68’s `single-expired` step and `coverage.timing`. Identify when a repaint actually occurred.
- [ ] AC4 Change the tests to match the repeated exit recordings or fix the difference. Separate expiry from drawing. `chunk-9s2a9ah9.js` (`Yle`, `gFo`) schedules expiry at 800 ms in both renderers. Verify: compare AS2 hint and restored guide with AC1 and use a controlled clock for the pending state. Account for the original 1332 ms sample without changing it.
- [ ] AC5 Link each series to its tests in R57 and R59 as applicable. Retain other gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use the existing sub-agent and background exit tests. Sample by elapsed time without requiring a change to take the snapshot. Preserve every trial, including ones with no output.

Use the stock harness for AS2 on conhost at 120x40 (ADR 0001). Save build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. Build unreachable cases from source and name the reason and symbols in `coverage`. If the recording contradicts this ticket, follow it and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: input/background-controls.
Touches shared: background Task dispatch and the exit hint after 60 and 68.
Out of scope: new Task types, F12 notification prose, queued prompts and unrelated dialogs.

## Hints (may be stale)

See `shell.rs` (`chat:killAgents`), `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs` and `apps/cli/src/adapters/input/tui/tests/background_footer/exit.rs` (`stay_keeps_shells_and_draft`) under the terminal adapter. Trace `chunk-vzy3971b.js` `CUs` and `chunk-4kww8cxy.js` `Ke` for the exit screen.

## Open questions

None.
