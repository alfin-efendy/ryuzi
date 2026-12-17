---
id: f10-extensions-and-hooks/41
type: story
title: "Managed settings restrict plugins and marketplaces"
status: ready-for-agent
blocked_by: []
covers: [R68]
areas: [plugins/managed-restrictions]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: Managed settings restrict plugins and marketplaces

## Outcome

`strictKnownMarketplaces` (alias `allowedMarketplaces`), `blockedMarketplaces`, `disableCommandPluginSources`, `disableSideloadFlags`, `appendPlugins`, `prependPlugins` and `pluginTrustMessage` restrict plugins as the reference does. Demo path: block a marketplace in managed settings and run `plugin marketplace add` on it.

## Why

Managed settings are unmeasured (product-parity/D35), and Ryuzi reads none of these keys. Spec: f10-extensions-and-hooks R68.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the seven managed plugin keys is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each of the seven keys in managed settings, then the commands, flags and plugin loads it restricts behave as recorded. Verify: a test per key at AS1 compares the fixture.
- [ ] AC3 The ledger row of R68 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec with a managed settings file in a temporary profile.

## Scope

Owns: plugins/managed-restrictions.
Touches shared: none.
Out of scope: Reading managed settings in general (F09), and `strictPluginOnlyCustomization` and `allowManagedHooksOnly` (F09).

## Open questions

None.
