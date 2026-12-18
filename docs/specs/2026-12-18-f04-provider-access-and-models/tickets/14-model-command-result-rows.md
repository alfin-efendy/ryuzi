---
id: f04-provider-access-and-models/14
type: story
title: "/model with an ID writes the recorded check and result rows"
status: draft
blocked_by: []
covers: [R25]
areas: [selection/model-command]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: /model with an ID writes the recorded check and result rows

## Outcome

`/model <id>` checks the ID with a one-token request, then switches, saves and writes the recorded "Set model to" rows. Demo path: run `/model claude-sonnet-4-6` against the mock Provider and compare the rows and the check request with the fixture.

## Why

Row R25 is partial: `tests/fixtures/selection/model-command-result-rows-120x40.json` is compared by no test. Ryuzi sends no check request at all, and it does not write the row that names `ANTHROPIC_MODEL` (`apps/cli/src/adapters/input/tui/conversation/login.rs`, `set`). Spec: f04-provider-access-and-models R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given an Active Model whose Provider serves the ID, when `/model claude-sonnet-4-6` is submitted, then one request goes to that Provider before the switch, with the ID unchanged as `model`, `max_tokens` 1, one user message whose text is `Hi`, and no `stream` key. The picker, a Combo and an alias send no such request. Verify: a test at the terminal seam compares those members with the fixture's `request` entries, with the mock Provider recording the request. The contents of `system` and `metadata` are not compared: the fixture does not record them, and the `system` text is prose sent to the Provider (ADR 0025).
- [ ] AC2 Given the check succeeded, then the result rows are those of the fixture's `rowForms` with the ID in place of the catalog label (ADR 0001): `Set model to <id> and saved as your default for new sessions`, a second row `.ryuzi\settings.json pins <id> — that applies on restart` when a project or local file pins another Model (the path is Ryuzi's, ADR 0005), and a second row `ANTHROPIC_MODEL is set to <id> — new sessions use that while it is set` when the variable names another Model. No second row is written when the choice equals the pin or the variable. The second row starts with ten spaces. Verify: a test at the terminal seam compares the rows of the fixture's "project pin" and "ANTHROPIC_MODEL" cases.
- [ ] AC3 Given the Provider answers the check with an error, then the Model does not change, nothing is saved, and one row says why: `Model '<id>' not found` for a not-found answer that names a model, `Model '<id>' isn't available for your account` for a permission refusal, and `API error: <message> · model not changed` for any other API error. Verify: a test at the terminal seam with a mock Provider that answers 404, 403 and 500. These rows are static reading of `chunk-00e0r7x5.js`, which no recording holds.
- [ ] AC4 The ledger row of R25 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: selection/model-command.
Touches shared: `apps/cli/src/adapters/input/tui/tests.rs` (new case) and `apps/cli/src/adapters/input/tui/conversation/login.rs` (the result rows).
Out of scope: the picker (delivered, R24); an ID that another Provider than the Active Model's serves, which keeps its present behaviour (no check request) until the question below is answered; the unsaved-settings rows (delivered); the no-access refusal, whose wording is Ryuzi's own (ADR 0036, delivered).

## Open questions

- ADR 0007 says no Model request of any kind goes out before a submitted prompt, and that slash-command input never triggers one. R25 and the recording send the check when `/model <id>` is submitted, before any prompt. Does the exception of ADR 0007's Consequences ("commands whose purpose is a request", such as `/compact`) cover the check? Waits for an owner ruling or an amendment of ADR 0007; AC1 and AC3 depend on the answer.
- Which Provider receives the check when the ID belongs to a Provider other than the Active Model's, or when the Session has no Active Model? Waits for the same ruling (ADR 0007 allows helper requests only to the Active Model's Provider).
