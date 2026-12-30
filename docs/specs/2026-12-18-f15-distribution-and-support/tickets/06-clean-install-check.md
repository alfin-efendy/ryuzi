---
id: f15-distribution-and-support/06
type: story
title: "The hand-fetched executable runs on a clean Windows account"
status: draft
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

The release executable, copied by hand to a clean Windows profile that holds no other assistant, answers `--help`, `--version` and `doctor` and exits, with the network turned off. Demo path: the recorded run on the clean profile.

## Why

R13 is `partial`: the tests run the built executable from fresh folders, not a copied release, and no check runs it on a clean profile (AS6). Spec: f15-distribution-and-support R13 (product-parity/D13).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The release executable that `make release` builds: `cargo build --locked --release` leaves `target\release\ryuzi.exe` (existing, `Makefile`). No published artifact exists, and the first release has no installer, so the run copies this file by hand.
- A clean Windows profile that a person provides (see the open question).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the file `make release` builds from the commit that the run's record names, copied by hand to a clean Windows profile with the network turned off, when `ryuzi --help`, `ryuzi --version` and `ryuzi doctor` run in a pipe, then each prints its answer and exits, and the record names the profile, the commit, the executable's SHA-256, each command's exit status and its first and last output line. `doctor` is allowed to report a missing profile folder. Verify: manual: the AS6 run's record holds these facts, and a person confirms it in the pull request.
- [ ] AC2 Given a decoy folder `.claude` with a marker file and a decoy `.claude.json` in the clean profile's home, and an access audit on both, when the three commands of AC1 have run, then both decoys are unchanged by hash and the audit lists no read and no write by the executable. Verify: manual: the AS6 run's record holds the hashes before and after and the audit's result.
- [ ] AC3 Given the commands of AC1 run in a profile whose home path holds a space, and in one where the executable's folder is read-only, then each still answers and exits. Verify: manual: the AS6 run's record holds both runs.
- [ ] AC4 The ledger row of R13 is `delivered` with the AS6 record as proof. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS6 of the root spec: the executable in an isolated operating-system profile.

## Edge cases to pin

- A home folder path with a space.
- No write access outside the profile.
- A profile that has no Visual C++ runtime: the record says whether the executable starts.

## Scope

Owns: distribution/clean-install.
Touches shared: none.
Out of scope: an installer (R14), an updater (R15), and the content of the answers (F01, ticket 02 of this spec).

## Hints (may be stale)

The record is Ryuzi's AS6 proof, kept with the pull request. Nothing under the user's real home may be used.

## Open questions

- Who provides the clean Windows profile, and how is the network turned off? This is the owner's call, because it needs an account or an isolated profile. The ticket waits for the answer.
