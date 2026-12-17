---
id: f09-settings-and-policy/19
type: story
title: "A tracked local settings file is recorded in the profile"
status: ready-for-agent
blocked_by: []
covers: [R39]
areas: [trust/tracked-local]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A tracked local settings file is recorded in the profile

## Outcome

A local settings file that git tracks counts as project settings in an untrusted repository, and the profile records `localSettingsSeenGitTracked` as recorded. Demo path: run a print run in such a repository and compare the profile with the recording.

## Why

The record that `additional-directories-git-tracked-local-print.json` names is compared by no test. Spec: f09-settings-and-policy R39.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a tracked local file in an untrusted repository, when a print run starts, then its grants are dropped with the notice and the profile equals `tests/fixtures/settings/additional-directories-git-tracked-local-print.json`. Verify: a test at the print seam compares the fixture.
- [ ] AC2 The ledger row of R39 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: trust/tracked-local.
Touches shared: none.
Out of scope: The trust dialog, which is delivered.

## Open questions

None.
