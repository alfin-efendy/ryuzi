---
id: f02-terminal-interaction/58
type: story
title: "The /powerup list teaches available features and remembers progress"
status: ready-for-agent
blocked_by: [24]
covers: [R73]
areas: [screen/powerup]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 58: The /powerup list teaches available features and remembers progress

## Outcome

Demo path: Open `/powerup`, watch a demo, try the practice key, finish a lesson and reopen the list.

## Why

The captured lesson snapshots omit animation frames and actions inside the practice box. Spec: f02-terminal-interaction R73.

## Interfaces

Consumes (exists at this ticket's base):
- The detailed transcript and hidden notices (from 24).
- The command menu, global state and Active Model catalogue (existing).

Produces:
- The tour opens the same lesson list as `/powerup`. Progress counts completed visible lessons against the visible total.

## Acceptance criteria

- [ ] AC1 Record `powerup-frames-120x40.json` through the stock harness. Extend `powerup-120x40.json` launch `powerup`. For each `◐ demo` capture timed frames through repetition or rest. For `◆ try it` record waiting and Shift+Tab. Exercise Up, Esc and Ctrl+C in a lesson, then reopen with partial progress. Keep the box, focus and saved ids. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Follow `launches` steps `powerup` through `list-esc` and `observed` for list order, Down wrap, Enter, completion, return focus, close and Ctrl+C. Save the recorded `powerupsUnlocked` ids in completion order. Verify: compare list frames at AS2 and state before and after restart at AS4.
- [ ] AC3 Match AC1 frame order, timing and practice-key transitions. Verify: replay with a controlled clock and compare successive box rows, including `l01-view` and `l01-view-later`.
- [ ] AC4 Apply D18 to `l07-view` through `l10-view`. Omit the unsupported GitHub installation row, worktree advice and cross-device lesson while unavailable. Name the Models of the Provider in use and use Ryuzi identity (ADR 0003). Recompute numbering, totals and completion from visible lessons. Verify: compare AS2 with the exclusions named in `coverage` and test two Provider catalogues.
- [ ] AC5 Update the proof and state of R73 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/powerup.
Touches shared: the shell frame and its input adapter.
Out of scope: the onboarding offers (59) and implementing the missing features.

## Open questions

None.
