---
id: f10-extensions-and-hooks/27
type: story
title: "Plugin manifest members are read and compared"
status: draft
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

A plugin's manifest members `homepage`, `repository`, `license`, `keywords`, `metadata`, `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled`, `network` and `experimental` are read as the reference reads them. Demo path: load a plugin whose `engines` range excludes the running version and read the plugin error.

## Why

The members after `author` are not compared, and nothing records the dependency and engine members. Spec: f10-extensions-and-hooks R48, R52. R52 says `network` decides what a plugin may reach. The reference's schema text says otherwise: the hosts it lists are "shown only: it is not checked, allows no host and limits nothing", for `plugin validate` to list (chunk-w5hzhzjk.js). The reference's code decides, so this ticket reads `network` and limits nothing.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the manifest members from `homepage` on and the members `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled`, `network` and `experimental` is recorded as a fixture beside the existing ones. The recording is made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in), in `--plugin-dir` runs observed through `system/init`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a manifest with each member of R48, then valid and invalid values give the recorded result and the recorded plugin errors. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given `dependencies`, `optionalDependencies`, `defaultEnabled`, `network` and `experimental`, then each acts as the AC1 recording shows. `dependencies` names plugins that must be enabled, a bare name resolving against the declaring plugin's own marketplace. `defaultEnabled` decides whether the plugin starts enabled when `enabledPlugins` has no value for it, and an explicit `enabledPlugins` value always wins. `network` is read, listed where `plugin validate` lists it (38) and limits nothing. `experimental` holds components whose shape may change, and what the components inside do is 28's. Verify: a test per member at AS5.
- [ ] AC4 Given `engines`, then a plugin whose range excludes the running version is not installed, updated or loaded, and the range check reads the key and compares the version that the open question below fixes. Verify: a test at AS5 compares the fixture.
- [ ] AC5 The ledger rows of R48, R52 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile.

## Scope

Owns: plugins/manifest.
Touches shared: none.
Out of scope: The components a manifest lists (28, 29), and the listing of `network` by `plugin validate` (38).

## Open questions

- Which key of `engines` does Ryuzi read, and which version does it compare? The reference reads the key `claude-code` as a semver range of its own version and ignores other keys (chunk-w5hzhzjk.js, "Versions of its hosts this plugin runs on"). Ryuzi's version is 0.1.0, so a range such as `>=2.1.320` would refuse every plugin written for the reference, against the owner's amendment of 2026-12-16 to ADR 0046 that existing plugins run unchanged. The choice needs an ADR or a ruling before this ticket is built.
