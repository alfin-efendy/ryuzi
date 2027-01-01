---
id: f04-provider-access-and-models/55
type: story
title: "Managed settings price an organization's usage"
status: draft
blocked_by: [26]
covers: [R42]
areas: [usage/managed-pricing]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 55: Managed settings price an organization's usage

## Outcome

An organization hands Ryuzi the `modelPricing` block that it wrote for the reference, in managed settings, and every spend figure follows its rates. Demo path: place a managed settings file with a multiplier and one override in the container, run `ryuzi -p --output-format json`, and compare the cost with the recording.

## Why

Row R42 is partial: 26 builds the form from the source and reads the user's settings. The reference honours the setting from managed settings only, or from a host that manages the Provider, so its behaviour can be recorded only with a managed source. Spec: f04-provider-access-and-models R42, ADR 0108.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `modelPricing`, which takes the value of one settings source and gives the prices, the multiplier and the problems it found (from 26).
- The managed settings file as the highest source, and the container image for its recordings, which f09-settings-and-policy/26 builds. It is a ticket of another spec.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded in the disposable container of ADR 0078 with the Linux build of 2.1.358, in print mode with `--output-format json`: a multiplier alone; an override alone and with a multiplier; a row with the older `cacheWrite` in place of one and of both write rates; a `longPrompt` with a prompt on each side of `abovePromptTokens`; a row that lacks a rate beside a good one; a multiplier of 0 and of 11; a row keyed by a Claude Model's ID for a request to its dated form, and both keys at once; a gateway's own Model ID; and the same block in the user's file alone. Each case holds `total_cost_usd`, `modelUsage.<model>.costUSD`, `costBasis`, stderr and the exit status. Verify: manual: the new fixture tests/fixtures/settings/managed-model-pricing-print.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each recorded managed block, when Ryuzi runs the same case in the container, then the cost of a Model with a row, its `costBasis` and the texts about bad parts equal the recording after the substitution of ADR 0003. A Model without a row costs 0 with `costBasis` `unknown` (ADR 0020, ADR 0108). Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `modelPricing` in managed settings and in the user's file, then the managed one is used whole, and no row, no multiplier and no old row of the user's applies. Verify: a print-mode test in the container.
- [ ] AC4 Where the recording differs from what 26 read in the source, then 26's rule and its unit tests follow the recording. Verify: the unit tests of `crates/ryuzi-engine/src/application/pricing.rs` hold the counts and the costs of the fixture.
- [ ] AC5 The ledger row of R42 names the new tests as proof, and its gap says only which Windows location of the managed file is not measured (product-parity/D35). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image of f09-settings-and-policy/26, with the mock Provider on the container's loopback.

## Scope

Owns: usage/managed-pricing.
Touches shared: the reader of 26.
Out of scope: how the managed file is found and read (F09), pricing that a host supplies (R19), and the form itself (26).

## Open questions

- The ticket waits for f09-settings-and-policy/26, a ticket of another spec, which builds the managed source and its container.
