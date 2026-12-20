---
id: f02-terminal-interaction/71
type: task
title: "Compare Ctrl+P and Ctrl+N with the arrows inside a multiline draft"
status: ready-for-agent
blocked_by: [32, 69]
covers: [R41, R44]
areas: [composer/vertical-keys]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 71: Compare Ctrl+P and Ctrl+N with the arrows inside a multiline draft

## Outcome

A replay shows where each key moves the cursor, when it recalls a prompt and how the unsent draft returns.

## Why

The empty draft in the footer recording cannot distinguish movement within the draft from immediate history recall. Spec: f02-terminal-interaction R41, R44.

## Interfaces

Consumes (exists at this ticket's base):
- The empty-draft arrow and history controls (from 32).
- The composer key handler after the deletion changes (from 69).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `multiline-history-keys-120x40.json` through the stock harness. Seed distinct history entries with the mock Provider. Start identical drafts with three unequal lines and the cursor in the middle line. In separate trials use Ctrl+P or Up through the top edge, then Ctrl+N or Down through the newest entry. Also start in the middle and move down first. Include a wrapped line and an empty draft. Verify: inspect the rows, drawn cursor, history label, restored draft and request list after every key.
- [ ] AC2 Change the tests to what the recording shows or fix the difference. Check vertical movement before either edge, recall at the edge and return to the saved draft. Verify: compare paired AS2 traces with AC1 and test the dispatch of each key at each boundary. Retain the empty-draft checks of `footer-badges-120x40.json` (`cases.select` and `cases.alt`).
- [ ] AC3 Add the comparisons to R41 and R44 and name remaining gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Run the composer replays and the `footer_arrows` and `footer_history` controls. Check draft offsets with the composer tests, including the column reached across a shorter row.

Use the stock harness for AS2 on conhost at 120x40 (ADR 0001). Save build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. Build unreachable cases from source and name the reason and symbols in `coverage`. If the recording contradicts this ticket, follow it and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: composer/vertical-keys.
Touches shared: `composer/keys_history.rs` after 69.
Out of scope: history search, Vim navigation, queued prompts and selectable footer items.

## Hints (may be stale)

Ryuzi currently calls `history_up` and `history_down` directly for Ctrl+P and Ctrl+N. In `chunk-vd2jpngb.js`, `Kr` routes Up and Down to `kn` and `An`. The Ctrl map `Dr` calls those same functions for P and N. Inspect the movement guard and history callbacks.

## Open questions

None.
