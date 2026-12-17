---
id: f15-distribution-and-support/06
type: story
title: "The hand-fetched executable runs on a clean Windows account"
status: ready-for-agent
blocked_by: []
covers: [R13]
areas: [distribution/clean-install]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The hand-fetched executable runs on a clean Windows account

## Outcome

A release executable, fetched by hand to a clean Windows account with an empty profile and no other assistant installed, answers `--help`, `--version` and `doctor`, and exits, without a network request. Demo path: the recorded run on the clean account.

## Why

R13 is `partial`: the tests run the built executable from fresh folders, not a fetched release, and no check runs it on a clean account (AS6). Spec: f15-distribution-and-support R13 (product-parity/D13).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a release executable of the pinned build, when it is fetched by hand to a clean Windows account, then `--help`, `--version` and `doctor` each answer and exit with no network request. Verify: the AS6 run's record names the account, the executable's digest and each result; a person confirms it.
- [ ] AC2 Given the same account, when the run ends, then no file of another assistant's installation or profile was read or written. Verify: the AS6 run's record lists the files touched.
- [ ] AC3 The ledger row of R13 has the state `delivered` with the AS6 record as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS6 of the root spec: the executable on a clean Windows account.

## Edge cases to pin

- An account whose home folder path has a space.
- No write access outside the profile.

## Scope

Owns: distribution/clean-install.
Touches shared: none.
Out of scope: an installer (R14), an updater (R15).

## Hints (may be stale)

No release artifact exists yet, so the run needs the build the owner names. The owner provides the clean account.

## Open questions

None.
