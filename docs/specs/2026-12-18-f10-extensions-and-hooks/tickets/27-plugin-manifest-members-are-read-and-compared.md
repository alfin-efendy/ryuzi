---
id: f10-extensions-and-hooks/27
type: story
title: "Plugin manifest members are read and compared"
status: ready-for-agent
blocked_by: []
covers: [R48, R52]
areas: [plugins/manifest]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Plugin manifest members are read and compared

## Outcome

A plugin's manifest members `homepage`, `repository`, `license`, `keywords`, `metadata`, `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled`, `network` and `experimental` are read as the reference reads them. Demo path: load a plugin whose `engines` range excludes the parity version and read the plugin error.

## Why

The members after `author` are not compared, and nothing records the dependency and engine members. Spec: f10-extensions-and-hooks R48, R52. `network` limits nothing: the reference's schema text says the hosts it lists are "shown only: it is not checked, allows no host and limits nothing", for `plugin validate` to list (chunk-w5hzhzjk.js).

The reference reads the key `claude-code` of `engines` as a semver range of its own version and ignores other keys (chunk-w5hzhzjk.js, "Versions of its hosts this plugin runs on"). Ryuzi compares that range with the parity version of the root spec, 2.1.358, and not with its own version (ADR 0046, amended 2027-01-01). The parity version is one constant, `comparator::VERSION` in `crates/ryuzi-engine/src/comparator.rs`. It still holds 2.1.337, and f04-provider-access-and-models/53 moves it. This ticket adds no second constant and does not change that one.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- `comparator::VERSION`, whose value f04-provider-access-and-models/53 moves to 2.1.358 (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the manifest members from `homepage` on and the members `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled`, `network` and `experimental` is recorded as a fixture beside the existing ones. The recording is made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in), in `--plugin-dir` runs observed through `system/init`. The cases of `engines` also install and update a plugin from a marketplace that is a local folder. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a manifest with each member of R48, then valid and invalid values give the recorded result and the recorded plugin errors. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given `dependencies`, `optionalDependencies`, `defaultEnabled`, `network` and `experimental`, then each acts as the AC1 recording shows. `dependencies` names plugins that must be enabled, a bare name resolving against the declaring plugin's own marketplace. `defaultEnabled` decides whether the plugin starts enabled when `enabledPlugins` has no value for it, and an explicit `enabledPlugins` value always wins. `network` is read, listed where `plugin validate` lists it (38) and limits nothing. `experimental` holds components whose shape may change, and what the components inside do is 28's. Verify: a test per member at AS5.
- [ ] AC4 Given `engines` with the key `claude-code`, when its range excludes the parity version, then the plugin is not installed, updated or loaded, with the recorded errors, in which the product's name is Ryuzi's and the version is the parity version. When the range holds that version, or `engines` has other keys only, then the plugin works. Verify: a test at AS5 compares the fixture. It builds its ranges from `comparator::VERSION` and not from a number of its own, so that it passes before and after f04-provider-access-and-models/53.
- [ ] AC5 The ledger rows of R48, R52 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile.

## Scope

Owns: plugins/manifest.
Touches shared: none.
Out of scope: The components a manifest lists (28, 29), and the listing of `network` by `plugin validate` (38).

## Open questions

None.
