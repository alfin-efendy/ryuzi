---
id: f02-terminal-interaction/24
type: story
title: "Verbose output and the detailed transcript show full results and reply times"
status: ready-for-agent
blocked_by: [04]
covers: [R16, R17, R23]
areas: [screen/detailed-transcript]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: Verbose output and the detailed transcript show full results and reply times

## Outcome

Demo path: Run a long Read, type a draft and open Ctrl+O. Inspect the reply time and Model, toggle Ctrl+E twice and close the panel.

## Why

The current panel tests miss full tool output and the recorded reply headers. Spec: f02-terminal-interaction R16, R17, R23.

## Interfaces

Consumes (exists at this ticket's base):
- `app:toggleTranscript` (from 03).
- `transcript:toggleShowAll` and `transcript:exit` (from 04).
- The existing panel and completion clock.

Produces:
- The starting `viewMode` is `default`, `verbose` or `focus`. Ctrl+O exposes hidden notices in the detailed transcript.

## Acceptance criteria

- [ ] AC1 Record `detailed-transcript-120x40.json` through the stock harness. Use a Read longer than its summary and two text replies. Cross `verbose` true and false with `viewMode` default, verbose, focus and invalid. Include conflicting settings and global state. With a draft, capture Ctrl+O, Ctrl+E twice and separate Esc, q and Ctrl+C exits. Repeat the two prompts in `message-timestamps-120x40.json` with `showMessageTimestamps` true and false in global state alone. Inspect `/config`. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match the initial view and truncated or full result in AC1. Use settings before global state for `verbose` (chunk-7vx50zq4.js `kd`). Read `viewMode` from settings alone and ignore invalid values (chunk-w5hzhzjk.js `viewMode`). Pass focus to 25. Verify: compare result rows at AS2 and unit test precedence.
- [ ] AC3 Show and hide the long result on Ctrl+E. Each exit preserves the draft and cursor. Verify: compare AC1 and `tests/fixtures/settings/settings-key-order-and-detailed-view-120x40.json` at AS2.
- [ ] AC4 For all 15 `message-timestamps-120x40.json` variants compare `main`, `detailedTranscript` and `afterClose`. Above each text reply draw `<stamp> <model>` using `timeFormat` and `timeZone` even with `showMessageTimestamps` absent or false. Verify: compare `stampRows`, `stamp.pattern` and `stamp.rightEdgeColumn` at AS2 using the Active Model id.
- [ ] AC5 Neither settings nor global state enables extra stamps or a `/config` toggle. In chunk-sk23fbq3.js `kd` loads the setting. In chunk-95501bc6.js `zj` and `Kj` give `to=It&&Ft`. Without `tengu_silk_hinge`, `Mc` admits only detailed assistant text and `rp` uses `fv`. The flag would enable `JGo` for eligible user, queued and assistant messages and the toggle in chunk-ysk8xgv5.js. Verify: compare AC1 global launches, main and detailed rows and the absent toggle.
- [ ] AC6 Update the proof and state of R16, R17, R23 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/detailed-transcript.
Touches shared: the shell frame and its input adapter.
Out of scope: the sidebar (48), focus rendering (25) and vendor flags.

## Open questions

None.
