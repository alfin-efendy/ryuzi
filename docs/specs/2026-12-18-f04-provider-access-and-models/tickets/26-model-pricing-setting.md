---
id: f04-provider-access-and-models/26
type: story
title: "modelPricing prices the reported spend at contracted rates"
status: ready-for-agent
blocked_by: [25]
covers: [R42]
areas: [usage/model-pricing]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: modelPricing prices the reported spend at contracted rates

## Outcome

`modelPricing` prices the cost lines of `/usage` and the budget at contracted rates. Demo path: set a multiplier and compare the cost lines.

## Why

Row R42 is partial: nothing records the reference's `modelPricing`, and Ryuzi applies its own pricing to the budget only. Spec: f04-provider-access-and-models R42.

## Interfaces

Consumes (exists at this ticket's base):
- The cost lines of the Usage tab, as `tests/fixtures/settings/status-config-and-cost-120x40.json` records them (from 25)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `modelPricing` with a multiplier and with an override, in the cost lines is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when `modelPricing` is set, then the cost lines equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 The ledger row of R42 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: usage/model-pricing.
Touches shared: the pricing table used by the budget (`crates/ryuzi-engine/src/adapters/output`).
Out of scope: the budget itself (F05).

## Open questions

None.
