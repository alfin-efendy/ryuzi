---
id: f10-extensions-and-hooks/32
type: story
title: "Marketplaces come from other sources and list, remove and update"
status: ready-for-agent
blocked_by: []
covers: [R56, R57]
areas: [plugins/marketplace-sources]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: Marketplaces come from other sources and list, remove and update

## Outcome

Marketplaces from GitHub, git, a URL, npm, a file or a zip are fetched with the git options and variables the reference reads, and `plugin marketplace list`, `remove` and `update` list, remove and refresh them. Demo path: add a marketplace from a local git folder and run `plugin marketplace list`.

## Why

Nothing records a marketplace from another source, and Ryuzi answers the three forms as unsupported. Spec: f10-extensions-and-hooks R56, R57.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the marketplace sources and `plugin marketplace list`, `remove` and `update` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a marketplace from each source, then it is fetched and recorded as the reference does, with `--sparse`, the git timeout, HTTPS first and a marketplace whose remote fails kept. Verify: a test at AS1 per source against loopback servers or local folders.
- [ ] AC3 Given `plugin marketplace list`, `remove` and `update`, then stdout, stderr and the exit status equal the recordings. Verify: a test at AS1 per form.
- [ ] AC4 Given `FORCE_AUTOUPDATE_PLUGINS`, then plugins update when automatic updates are off. Verify: a test at AS1.
- [ ] AC5 The ledger rows of R56, R57 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, with loopback servers and local git folders.

## Scope

Owns: plugins/marketplace-sources.
Touches shared: none.
Out of scope: Adding a directory marketplace (31). The recording uses only loopback addresses and local folders.

## Open questions

None.
