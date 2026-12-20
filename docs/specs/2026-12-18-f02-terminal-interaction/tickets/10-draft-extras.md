---
id: f02-terminal-interaction/10
type: story
title: "The draft completes emoji shortcodes"
status: ready-for-agent
blocked_by: []
covers: [R52]
areas: [composer/emoji]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The draft completes emoji shortcodes

## Outcome

Demo path: Type `:smi`, choose a row and type `:smile:` separately. Both paths insert emoji when completion is enabled.

## Why

The draft has no shortcode suggestions. Spec: f02-terminal-interaction R52.

## Interfaces

Consumes (exists at this ticket's base):
- The draft, suggestion menu and settings reader (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `emoji-completion-120x40.json` through the stock harness. Try `:s`, `:sm`, `:smi`, Down and Tab, then Esc on a fresh menu. Type `:smile:` and an unknown name at the start, after whitespace and inside a word. Repeat with `emojiCompletionEnabled` false. Keep the selected row, replacement and cursor. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match the suffix and replacement rules of chunk-7efwbsvy.js `eTe` and `TTo`. The popup needs at least two characters from `a-z0-9_+-` after a colon at the start or after whitespace. Rank substring matches by prefix first, then shorter names, preserving table order for ties. Verify: unit tests against chunk-djgh05t1.js `getEmojiSuggestions` and its limit `c=20`.
- [ ] AC3 The menu, selection, dismissal, draft and cursor match AC1 at every key. Disabling completion suppresses both replacement and suggestions. Verify: AS2 replays both settings.
- [ ] AC4 Update the proof and state of R52 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: composer/emoji.
Touches shared: the shell frame and its input adapter.
Out of scope: spelling (42) and invisible characters (43).

## Open questions

None.
