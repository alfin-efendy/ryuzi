---
id: f10-extensions-and-hooks/41
type: story
title: "Managed settings restrict plugins and marketplaces"
status: draft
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

Nothing records the managed plugin keys yet, and Ryuzi reads none of them. Spec: f10-extensions-and-hooks R68. They are measured in the disposable Docker container image that f09-settings-and-policy/26 builds (product-parity/D35).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the seven managed plugin keys is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. It is taken in the container image: the reference's Linux build of version 2.1.337 with `/etc/claude-code` written inside the container, against the mock Provider with a dummy key and no account. Nothing is written to a folder or a registry key of the development machine. Verify: manual: the fixture exists, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC2 Given each of the seven keys in managed settings, then the commands, flags and plugin loads it restricts behave as recorded. Verify: a test per key at AS1 compares the fixture.
- [ ] AC3 The ledger row of R68 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec, run inside the container image, with a managed settings file in Ryuzi's own system folder there.

## Scope

Owns: plugins/managed-restrictions.
Touches shared: none.
Out of scope: Reading managed settings in general (F09), and `strictPluginOnlyCustomization` and `allowManagedHooksOnly` (F09).

## Open questions

- Waits for f09-settings-and-policy/26, which builds the container image and Ryuzi's managed settings reader. This ticket becomes ready-for-agent once 26 is done, with the image and the reader added under Consumes.
