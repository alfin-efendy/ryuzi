---
id: f11-peer-and-control-protocols/36
type: story
title: "The client changes the Model and thinking budget and lists Models"
status: ready-for-agent
blocked_by: [02]
covers: [R45]
areas: [control/model]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: The client changes the Model and thinking budget and lists Models

## Outcome

`set_model`, `set_max_thinking_tokens` and `list_models` change the Session's Model and thinking budget and list the Models it may select. Demo path: write `list_models` and then `set_model`.

## Why

Nothing records `set_model`, `set_max_thinking_tokens` or `list_models`. Spec: f11-peer-and-control-protocols R45.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `set_model`, `set_max_thinking_tokens` and `list_models` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `list_models`, then the reply lists the Models as recorded, with Ryuzi's own Models in place of the vendor's (ADR 0037). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `set_model` and `set_max_thinking_tokens`, then the next request uses them. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R45 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/model.
Touches shared: none.
Out of scope: how a Model is chosen and what thinking does (F04, F05).

## Open questions

None.
