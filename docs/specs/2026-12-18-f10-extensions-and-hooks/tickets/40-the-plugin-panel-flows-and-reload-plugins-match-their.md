---
id: f10-extensions-and-hooks/40
type: story
title: "The plugin panel flows and /reload-plugins match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R66, R67]
areas: [plugins/panel-and-reload]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The plugin panel flows and /reload-plugins match their recordings

## Outcome

The `/plugin` panel's install, enable, disable and remove flows match `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json`, and `/reload-plugins` activates pending plugin changes in the running session. Demo path: install a plugin in the panel and run `/reload-plugins`.

## Why

The flows are compared only for the files they write, and `/reload-plugins` is a row of the command table only. Spec: f10-extensions-and-hooks R66, R67.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/reload-plugins` and the plugin folder watch and refresh variables is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json`, then each flow's screens equal the recording, not only its files. Verify: a test at AS2 compares the screens.
- [ ] AC3 Given a pending plugin change, when `/reload-plugins` runs, then the session's plugins, skills and commands follow it as recorded. Verify: a test at AS2 compares the fixture.
- [ ] AC4 Given the watch and refresh variables, then changes are picked up as they allow. Verify: a test per variable.
- [ ] AC5 The ledger rows of R66, R67 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, as the root spec defines it.

## Scope

Owns: plugins/panel-and-reload.
Touches shared: none.
Out of scope: The command-line `plugin` forms (31 to 39).

## Open questions

None.
