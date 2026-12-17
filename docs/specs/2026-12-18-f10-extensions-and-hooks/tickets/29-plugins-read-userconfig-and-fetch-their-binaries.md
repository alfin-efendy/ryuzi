---
id: f10-extensions-and-hooks/29
type: story
title: "Plugins read userConfig and fetch their binaries"
status: ready-for-agent
blocked_by: []
covers: [R51, R53]
areas: [plugins/config-and-binaries]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Plugins read userConfig and fetch their binaries

## Outcome

A plugin's `userConfig` options are set at install or by `plugin configure` and kept in `pluginConfigs`, and its `binaries` are fetched into its `bin` folder at install, pinned by SHA-256. Demo path: install a plugin with a `userConfig` option and read `pluginConfigs`.

## Why

Nothing records `userConfig`, `plugin configure` or `binaries`, and Ryuzi reads and fetches none. Spec: f10-extensions-and-hooks R51, R53.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `userConfig`, `plugin configure` and `binaries` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a plugin with `userConfig`, when it is installed and when `plugin configure` runs, then the options are asked and stored in `pluginConfigs` as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a plugin with `binaries`, when it is installed, then each is fetched into `bin` and checked against its SHA-256, and a mismatch refuses the install. Verify: a test at AS1 against a loopback server.
- [ ] AC4 The ledger rows of R51, R53 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the settings files and a loopback server.

## Scope

Owns: plugins/config-and-binaries.
Touches shared: none.
Out of scope: The install command itself (33). The recording uses only loopback addresses.

## Open questions

None.
