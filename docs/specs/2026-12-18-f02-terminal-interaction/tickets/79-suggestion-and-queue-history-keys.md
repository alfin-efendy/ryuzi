---
id: f02-terminal-interaction/79
type: story
title: "Route Ctrl+P and Ctrl+N through suggestions and queued prompts"
status: ready-for-agent
blocked_by: []
covers: [R57, R55]
areas: [composer/suggestion-history]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 79: Route Ctrl+P and Ctrl+N through suggestions and queued prompts

## Outcome

Demo path: Move through slash suggestions with Ctrl+N and Ctrl+P. Close the menu, queue a prompt during a Turn and compare Ctrl+P with Up.

## Why

The list and queue take arrows before the draft, but a Ctrl key can reach history first. Spec: f02-terminal-interaction R57, R55.

## Interfaces

Consumes (exists at this ticket's base):
- The existing suggestion lists, `Shell::recall_waiting`, multiline draft movement and mock Provider queue controls.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `suggestion-queue-keys-120x40.json` first in fullscreen. Seed distinct history. Compare Ctrl+P with Up and Ctrl+N with Down in matched trials on an open slash list and an @ file list. Cross both ends and accept with Tab. With a held Turn queue one then two distinct prompts. Try the pairs with an empty draft, a multiline draft at its top and middle, and suggestions over the queue. Verify: capture focus, completion, cursor, history and queue rows after each key. Release the Turn and compare request order and contents.
- [ ] AC2 Give the active suggestions first use of the keys. In `chunk-7efwbsvy.js` Ctrl+P calls `Ni` and Ctrl+N calls `Wi` when no chord is pending. They also handle `autocomplete:previous` and `autocomplete:next`. Verify: replay AC1, test a pending chord and a no-match row, and check that a consumed key neither edits the queue nor recalls history.
- [ ] AC3 With the list closed, follow the recorded Up path for Ctrl+P, including the point where queued prompts return for editing. `chunk-vd2jpngb.js` `Dr` uses `kn` and `An` for P and N. `chunk-7efwbsvy.js` `q0` checks editable prompts before history. `chunk-95501bc6.js` `UNs` supplies the queue’s `take`. Verify: compare the restored draft, cursor, order and remaining queue with AC1 and `queued-prompt-120x40.json` `expected.up`. Test that no prompt is sent twice.
- [ ] AC4 Keep ordinary row movement and recall at an edge when no list or queue takes the key. Verify: replay `multiline-history-keys-120x40.json` in `terminal_composer`, including the wrapped line and Ctrl+N moving down first. Check detailed transcript scrolling separately.
- [ ] AC5 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_discovery`, `terminal_waiting`, `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling` and report the results.
- [ ] AC6 Update R57 and R55 in the ledger with the tests, any finding the recording disproved and the gaps still open. Keep other tickets’ gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use the discovery tests for list focus, the waiting tests for queued requests and dispatch tests for single actions.

Use the stock `tools/conpty-capture` harness for AS2 on conhost at 120x40 (ADRs 0001 and 0083). Save compact observations, build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. For unreachable cases, build from source and name the file, symbol and reason in `coverage`. If a recording disproves a finding, follow the recording, pin it with a test and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: composer/suggestion-history.
Touches shared: `Composer::list_key`, `Shell::dispatch` at Up and `Shell::recall_waiting`.
Out of scope: Changing suggestion contents, the history file, Vim motions or queue chords.

## Hints (may be stale)

`composer/completion.rs` matches Up and Down. In `shell.rs` the empty-draft queue guard matches only Up. `composer/keys_history.rs` already pairs the keys for `vertical`.

## Open questions

None.
