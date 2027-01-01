---
id: f04-provider-access-and-models/14
type: story
title: "/model with an ID writes the recorded check and result rows"
status: ready-for-agent
blocked_by: []
covers: [R25]
areas: [selection/model-command]
size: M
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

Row R25 is partial: `tests/fixtures/selection/model-command-result-rows-120x40.json` is compared by no test. Ryuzi sends no check request at all, and it does not write the row that names `ANTHROPIC_MODEL` (`apps/cli/src/adapters/input/tui/conversation/login.rs`, `set`). ADR 0007 (amended 2027-01-01) allows the check and sets its limits. No recording holds the rows of a refused check. They are read from `chunk-00e0r7x5.js`, and since 2.1.352 an ended subscription gets a readable row where the raw error `OAuth authentication is currently not allowed` stood before (changelog 2.1.352). Spec: f04-provider-access-and-models R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given an Active Model whose Provider serves the ID, when `/model claude-sonnet-4-6` is submitted, then one request goes to that Provider before the switch, with the ID unchanged as `model`, `max_tokens` 1, one user message whose text is `Hi`, and no `stream` key. No such request is sent by the picker, a Combo or an alias, for an ID that another Provider serves, in a Session without an Active Model, or to a Provider whose wire takes no output limit of one token (the ChatGPT subscription); the command then works as it did before. Verify: a test at the terminal seam compares those members with the fixture's `request` entries, with the mock Provider recording the request, and a case for each of the six that send none. The contents of `system` and `metadata` are not compared: the fixture does not record them, and the `system` text is prose sent to the Provider (ADR 0025).
- [ ] AC2 Given the check succeeded, then the result rows are those of the fixture's `rowForms` with the ID in place of the catalog label (ADR 0001): `Set model to <id> and saved as your default for new sessions`, a second row `.ryuzi\settings.json pins <id> — that applies on restart` when a project or local file pins another Model (the path is Ryuzi's, ADR 0005), and a second row `ANTHROPIC_MODEL is set to <id> — new sessions use that while it is set` when the variable names another Model. No second row is written when the choice equals the pin or the variable. The second row starts with ten spaces. Verify: a test at the terminal seam compares the rows of the fixture's "project pin" and "ANTHROPIC_MODEL" cases.
- [ ] AC3 The reference's row for a check that fails is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, for the answers 404 `not_found_error` that names the model, 403 `permission_error`, 403 with the message `OAuth authentication is currently not allowed for this organization.`, 401 `authentication_error`, 500, and a port that refuses the connection. Verify: manual: the new fixture tests/fixtures/selection/model-command-refusals-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC4 Given each of these answers, then the Model does not change, nothing is saved, and one row says why, as recorded. The source gives `Model '<id>' not found`, `Model '<id>' isn't available for your account`, `Authentication failed. Please check your API credentials.`, `API error: <message> · model not changed` and `Network error. Please check your internet connection · model not changed`. Where the recording differs, it decides. Verify: a test at the terminal seam compares the fixture, with a mock Provider that gives each answer.
- [ ] AC5 The ledger row of R25 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: selection/model-command.
Touches shared: `apps/cli/src/adapters/input/tui/tests.rs` (new case) and `apps/cli/src/adapters/input/tui/conversation/login.rs` (the result rows).
Out of scope: the picker (delivered, R24); an ID that another Provider than the Active Model's serves, which keeps its present behaviour without a check (ADR 0007); the unsaved-settings rows (delivered); the no-access refusal, whose wording is Ryuzi's own (ADR 0036, delivered).

## Open questions

None.
