---
id: f02-terminal-interaction/43
type: story
title: "The draft and transcript reveal hidden characters"
status: ready-for-agent
blocked_by: []
covers: [R54]
areas: [composer/hidden-characters]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: The draft and transcript reveal hidden characters

## Outcome

Demo path: Paste text containing a zero-width space, then compare the draft and tool output with hidden characters on and off.

## Why

Invisible input can change a command without changing its visible letters. Spec: f02-terminal-interaction R54.

## Interfaces

Consumes (exists at this ticket's base):
- The existing paste, transcript and tool result renderers.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `hidden-characters-120x40.json` through the stock harness. Paste a zero-width space, no-break space and tab between visible letters. Submit and return that text in a reply and a tool result. Capture the draft, cursor, request text and each displayed box with `CLAUDE_CODE_SHOW_HIDDEN_CHARACTERS` unset, 1 and 0. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Apply `RYUZI_SHOW_HIDDEN_CHARACTERS` (ADR 0004) to the same spans as AC1. Keep the original text in the submission. With no vendor flag use only the variable (chunk-wt4btwz5.js `CLAUDE_CODE_SHOW_HIDDEN_CHARACTERS`). Verify: compare AS2 rows and cursor and the mock Provider request in each case.
- [ ] AC3 Update the proof and state of R54 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: composer/hidden-characters.
Touches shared: the shell frame and its input adapter.
Out of scope: emoji and spelling.

## Open questions

None.
