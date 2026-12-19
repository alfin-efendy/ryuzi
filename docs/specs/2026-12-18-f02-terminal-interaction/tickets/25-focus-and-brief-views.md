---
id: f02-terminal-interaction/25
type: story
title: "The /focus command toggles focus view"
status: ready-for-agent
blocked_by: [03, 24]
covers: [R18]
areas: [screen/focus]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: The /focus command toggles focus view

## Outcome

Demo path: Run `/focus` before and after a Turn and check which prompt, summary and reply remain visible.

## Why

The menu lists the command but Enter leaves the view unchanged. Spec: f02-terminal-interaction R18.

## Interfaces

Consumes (exists at this ticket's base):
- The global `app:toggleTranscript` action (from 03).
- The starting `viewMode` including `focus` (from 24).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `focus-view-120x40.json` through the stock harness. Run `/focus` twice around Turns with tool results. Capture the focused and ordinary views and Ctrl+O round trip. Relaunch with saved `briefTranscript`. Try classic and fullscreen with `viewMode` unset and set to focus. Save the system rows and global state. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match AC1 filtering, summary, enabled and disabled messages and `briefTranscript` after exit and restart. Verify: compare AS2 rows and the profile at AS4.
- [ ] AC3 In classic, match the recorded refusal or clearing of saved focus. Preserve the settings advice, `/tui fullscreen` and `RYUZI_NO_FLICKER` substitutions (chunk-apeq4vjx.js `focus`, ADRs 0003 and 0004). Verify: AS2 checks each classic launch.
- [ ] AC4 Update the proof and state of R18 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/focus.
Touches shared: the shell frame and its input adapter.
Out of scope: brief mode (49).

## Open questions

None.
