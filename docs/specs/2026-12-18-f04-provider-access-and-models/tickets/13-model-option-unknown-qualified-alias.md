---
id: f04-provider-access-and-models/13
type: story
title: "--model with an unknown qualified alias matches its recording"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [selection/model-option]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: --model with an unknown qualified alias matches its recording

## Outcome

The shell launched with `--model` or `ANTHROPIC_MODEL` naming an ID that the Provider's empty listing does not rule out, or a Provider-qualified ID, opens and sends the Model as the recording shows, within the differences that ADR 0001 and ADR 0036 decide. Demo path: launch with `--model anthropic::claude-sonnet-4-6`, submit one prompt and read the request at the mock Provider.

## Why

Row R22 is partial: `tests/fixtures/selection/launch-model-unknown-qualified-alias-120x40.json` is compared by no test. The recording is of the reference, which has one Provider, a built-in catalog and no `provider::model` form, so some of its rows have no counterpart in Ryuzi (research/register.md, "Differences under ADR 0001"). Spec: f04-provider-access-and-models R22.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the cases "flag, unknown ID" and "ANTHROPIC_MODEL, unknown ID" of the fixture (the ID `no-such-model-c04`) and a Provider whose listing is empty, when the recorded steps run (Ctrl+O twice, `/status` and Esc, `/model` and Esc, one prompt, Ctrl+C twice), then the shell opens, the header row, the Model row of `/status`, the checked picker entry and the `Kept model as` row name the ID as given, the turn request carries it unchanged, the exit status is 0, no Model or settings key is written to the profile, and the resume hint repeats `--model no-such-model-c04` for the option and does not for the variable. Verify: a test at the terminal seam compares those rows, the request and the files with the fixture.
- [ ] AC2 Given the cases "flag, provider-qualified ID" and "ANTHROPIC_MODEL, provider-qualified ID" (`anthropic::claude-sonnet-4-6`), when the same steps run, then the turn request goes to the Anthropic Provider with `claude-sonnet-4-6` as its `model`, where the reference sends the whole string (ADR 0001, ADR 0036), the resume hint equals the recording's, and nothing is written to the profile. Verify: a test at the terminal seam compares the request destination, its `model`, the hint and the files.
- [ ] AC3 The ledger row of R22 names the new tests as proof and states the rows left to other decisions. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: selection/model-option.
Touches shared: `apps/cli/tests/terminal_model.rs` (new case).
Out of scope: the rows with no counterpart without a built-in catalog, which no criterion compares: the warning row "isn't recognized" (R30, 17), the catalog labels in the header and the picker (ADR 0001), the start-up effort notice and the picker's effort row of the recording, the picker entries 1 to 5, and the session-naming request (ADR 0007, 16); the two alias cases of the fixture (an alias exists only through a Provider's catalog or the user's configuration, 15); the unknown-Provider refusal (delivered, R49).

## Open questions

None.
