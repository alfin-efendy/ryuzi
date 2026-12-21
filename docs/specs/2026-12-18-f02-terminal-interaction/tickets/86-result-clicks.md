---
id: f02-terminal-interaction/86
type: story
title: "Open and close a result in the transcript with a click"
status: ready-for-agent
blocked_by: []
covers: [R80]
areas: [screen/result-clicks]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 86: Open and close a result in the transcript with a click

## Outcome

Demo path: Click a collapsed result, inspect the rows it reveals and click it again. Compare that change with opening and leaving the detailed transcript.

## Why

The fullscreen offer promises expansion. Ryuzi routes a press on a result to selection alone. Spec: f02-terminal-interaction R80. R17 owns Ctrl+O and R22 owns selection.

## Interfaces

Consumes (already present):
- The visible transcript range, mouse reports and selection in the shell.
- Tool results, grouped rows and the detailed transcript.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Before building, record `result-clicks-120x40.json` through the stock harness in fullscreen and classic. Use the cases below. Check `sE` for eligibility and `wm` for collapse timing in `chunk-95501bc6.js` where a snapshot cannot distinguish them. Verify: inspect each target, input, visible rows, hints, scroll position, selection, draft, cursor and mock request list before and after each step.
- [ ] AC2 Match which cells open a result and which close it. Follow the same entry after it moves on screen. Match the recorded contents, spacing and neighbouring rows, including any reply block that actually opens. Verify: replay AC1 in `terminal_tool_rows` and test the cell mapping after scrolling past a wrapped row.
- [ ] AC3 Match the interaction with selection. In `chunk-95501bc6.js`, `Xx` lets links through and `wm`'s `Mi` ignores blank cells. It opens immediately but schedules closing with `Cp` (250 ms), retries during a drag and cancels on text selection. Verify: test the timer with a controlled clock and compare AC1's clicks, selection cells and clipboard writes.
- [ ] AC4 Match the view and individual row states after each Ctrl+O. Preserve the recorded draft and cursor. Verify: replay the paired runs and compare `grouped-bash-120x40.json` (`expected.detail`) as the control without a click. Check the same tool results reach the mock Provider.
- [ ] AC5 The new replay and the shared terminal tests pass. Verify: run `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` and report the results.
- [ ] AC6 Update R80 in the ledger with the comparisons and any remaining gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use AS2 on conhost at 120x40 with the stock harness and a loopback mock Provider (ADRs 0001 and 0083). Save build 2.1.337, case file, evidence id, inputs and observations under `tests/fixtures/terminal/`. Keep raw captures outside the repository.

Use `sgr` and `raw` from stock f02-27, `driver/f02_27_cases.py`. Follow `mouse-selection-120x40.json` (`conditions`, cases `clicks` and `vars-*`). Send button 0 press and release at the same cell, one-based column then row on the wire. Locate the target in each new frame. Record mouse modes separately from the effect of injected reports. Use the clipboard stand-in.

If a recording contradicts the finding, build what it shows, pin it with a test and report the difference. For unreachable cases follow the source and cite file, symbol and reason in `coverage`. Stop for a decision only if recording and source disagree, two behaviours remain possible or an ADR must change.

## Edge cases to pin

- Reuse Bash `seq 1 12` from `detailed-transcript-120x40.json` (`matrix`, `classicshort` and `cmd-default-False`). Distinguish the truncated lines from a summary. If fullscreen groups the call, also try the individual result inside the opened group. Record any missing target.
- Use the mixed read, search and listing in `grouped-bash-120x40.json` (`expected.groups`). Click the group and then the same entry again. Repeat for the single result. Separate the presses by more than 500 ms to avoid multi-click selection (`chunk-jejvrp4j.js`, `Wh`, `GJt`). Compare a rapid double click separately.
- Compare a neighbouring short reply and a long reply with a fenced block. Try any collapsed reply marker and plain reply text separately.
- Leave an unsent draft. Press Ctrl+O twice before clicking, then in a separate trial between opening and closing, and again after closing. Capture each transition. Compare a drag on the open result, a blank cell and a click with clicks disabled (`vars-clicks`, ADR 0004).

## Scope

Owns: screen/result-clicks.
Touches shared: `Shell::mouse` inside the transcript, `Frame::transcript_view` and `Entry::transcript_rows`. Check the existing `app:toggleTranscript` branch of `Shell::bind` against AC1.
Out of scope: draft clicks (87), new keybindings, tool execution and changes to Conversation History.

## Hints (may be stale)

- In `chunk-95501bc6.js`, `sE` passes `wf` as `Cs` to `isItemClickable`. It accepts `collapsed_read_search` and checks `isResultTruncated` for ordinary successful tool results outside verbose and detailed views. Plain assistant text has no general toggle there. `pf` (`xw`) adds or deletes the `Qm` key. `ki` reads it for per-item verbose output.
- In `chunk-z0vtgbmd.js`, Global Ctrl+O binds `app:toggleTranscript`. In `chunk-7efwbsvy.js`, `iD` calls the screen callback after the brief-mode guard. `xzn` switches between prompt and transcript.

## Open questions

None.
