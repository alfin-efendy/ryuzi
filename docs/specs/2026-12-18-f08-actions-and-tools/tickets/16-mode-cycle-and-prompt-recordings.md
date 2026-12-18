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

The footer notice of the mode cycle and the prompts for a saved Bash rule, an amended edit, a notebook edit and the web choices match their recordings, the WebSearch choices within the deviation of ADR 0053. Demo path: cycle the modes and open each prompt and compare each grid with its recording.

## Why

`tests/fixtures/authorization/auto-notice-window-120x40.json`, `tests/fixtures/authorization/edit-saved-bash-rule-120x40.json`, `tests/fixtures/authorization/edit-prompt-amend-shift-tab-120x40.json`, `tests/fixtures/authorization/notebook-permission-shifttab-120x40.json` and `tests/fixtures/authorization/web-prompt-choices-120x40.json` are compared by no test. Spec: f08-actions-and-tools R31, R35, R36, R37.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/authorization/auto-notice-window-120x40.json`, when its keys are sent, then the footer and the notices equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/authorization/edit-saved-bash-rule-120x40.json`, when its keys are sent, then the prompt, the saved rule and the run equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/authorization/edit-prompt-amend-shift-tab-120x40.json` and `tests/fixtures/authorization/notebook-permission-shifttab-120x40.json`, when their keys are sent, then the prompts and the amended choices equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 Given `tests/fixtures/authorization/web-prompt-choices-120x40.json`, when its keys are sent, then the prompt and the saved choice equal the recording and no request is sent before approval, within the deviation of ADR 0053. Verify: a test at the shell seam compares the fixture.
- [ ] AC5 The ledger rows of R31, R35, R36, R37 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: permission/prompts.
Touches shared: none.
Out of scope: the keys that cycle the modes (F02) and the pending-call rules (17).

## Open questions

None.
