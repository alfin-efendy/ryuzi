---
id: f09-settings-and-policy/04
type: story
title: "--setting-sources loads only the listed sources"
status: ready-for-agent
blocked_by: [03]
covers: [R6]
areas: [settings/source-filter]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: --setting-sources loads only the listed sources

## Outcome

`--setting-sources` loads only the listed user, project and local sources, never filters `--settings`, and refuses an unknown source with exit 1 and no request. Demo path: run `ryuzi -p --setting-sources user` in a workspace whose project file sets `model`, and compare the Model sent with the recording.

## Why

Ryuzi shows `--setting-sources` in help only and refuses it as an unsupported invocation. Spec: f09-settings-and-policy R6.

## Interfaces

Consumes (exists at this ticket's base):
- The behaviour that ticket 03 builds (from 03).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `--setting-sources` with one or two of the three names, when a print run starts, then only those files apply and `--settings` still applies, as `tests/fixtures/settings/setting-sources-print.json` records. Verify: a test at the print seam compares the fixture.
- [ ] AC2 Given an unknown source name, when a print run starts, then it ends with exit 1, the recorded stderr and no request. Verify: a test at the print seam compares the fixture.
- [ ] AC3 The ledger row of R6 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: settings/source-filter.
Touches shared: none.
Out of scope: Safe mode (05) and restricted mode (06).

## Open questions

None.
