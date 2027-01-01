---
id: f08-actions-and-tools/16
type: story
title: "The mode cycle and the Bash, file and web prompts match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R31, R35, R36, R37]
areas: [permission/prompts]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The mode cycle and the Bash, file and web prompts match their recordings

## Outcome

The footer of the mode cycle matches `auto-notice-window-120x40.json` at every step, and the comparator's timed notice `auto mode disabled by settings` is not drawn at any time, as ADR 0025 decides. Demo path: press Shift+Tab three times in the composer, wait out the recorded window and compare the footer rows and row 35 with the recording.

## Why

`tests/fixtures/authorization/auto-notice-window-120x40.json` is compared by no test, and the ledger's gap of R31 names it. The prompts of R35, R36 and R37 are delivered and compared already: `edit_saved_bash_rule`, `edit_prompt_amend_shift_tab`, `notebook_permission_shifttab` and `web_prompt_choices` are the proofs the ledger lists, so they are guards here. What 2.1.353 changed in R35's prompt is built by 34. Spec: f08-actions-and-tools R31, R35, R36, R37, with the deviation of ADR 0025 (no auto mode, no notice for it) and of ADR 0053 for WebSearch.

## Interfaces

Consumes (exists at this ticket's base):
- The Shift+Tab cycle of `default`, `acceptEdits` and `plan`, without auto mode (existing, ADR 0025).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the keys of `tests/fixtures/authorization/auto-notice-window-120x40.json` (Shift+Tab three times, then the waits of its cases), when the shell's ticks advance past the longest recorded `clearAfterKeyMs` of 14 s, then after each press row 39 equals the recorded footer of that step, with the recording's `{agentsSuffix}` left out because `← for agents` is drawn only once its view is delivered (ADR 0025), and row 35 holds no `auto mode disabled by settings` at any sampled moment. Verify: a test at the shell seam replays the fixture's steps and compares row 39 and the absence of the notice on row 35 at each recorded moment.
- [ ] AC2 The ledger row of R31 in `ledger.md` has the state `delivered` with the new test as proof, and its text names the omitted notice as the deliberate difference of ADR 0025. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. Guards, not criteria: the tests the ledger lists for R35, R36 and R37 keep passing.

## Scope

Owns: permission/prompts.
Touches shared: none.
Out of scope: the keys that cycle the modes (F02) and the pending-call rules (17).

## Open questions

None.
