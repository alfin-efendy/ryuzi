---
id: ci-security-pipeline/00
type: epic
title: "CI and security pipeline on GitHub Actions"
status: in-progress
approved: "2026-12-31 by alfin-efendy"
approved_digest: "sha256:8886acdc06504fe6e2bd2abc43cbcfbbcd2fd4cc08c367d20cd065a4632a80f1"
spec: docs/specs/2026-12-31-ci-security-pipeline/spec.md
spec_digest: "sha256:8c20d17c46c6d6c62ad53dd66a882c4556bfc50830c68a1419d856044d96e5a3"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: CI and security pipeline on GitHub Actions

## Outcome

Each pull request into `main` shows "CI Gate" and "Security Gate", and a merge no longer needs a person who ran the checks by hand. Once the repository is public, GitHub enforces both gates.

## Why

Today the repository has no workflow, so every check depends on somebody running it. Spec: ci-security-pipeline Summary, Intent and success.

## Success criteria

- SC1: "CI Gate" is red for a broken Linux test, a type error in Windows code and a Clippy warning, and green without a fault (ticket 13).
- SC2: "Security Gate" is red for a made-up Google OAuth client secret, and the log does not show the value (ticket 13).
- SC3: "Security Gate" is red for a dependency version with a published advisory (ticket 13).
- SC4: the first Windows run started by hand names every failing test of the default lane (ticket 15).
- SC5: a pull request with a code change uses at most 100 Linux minutes over both workflows (ticket 15).
- SC6: "CI Gate" and "Security Gate" each answer at most 10 minutes after the run of a pull request with a code change starts (ticket 15).

## Binding constraints

- The repository is private on a personal Free account. Its monthly 12 USD of compute is about 2,000 Linux minutes, or 1,200 Windows minutes, or 193 macOS minutes, from one shared pool. When it is used up, runs stop until the next month.
- A private Free repository cannot force a merge to wait for a check, and it has no CodeQL, secret scanning, push protection or environments. All of these are free once the repository is public, and so are the minutes.
- Caches hold at most 10 GB, and artifacts at most 500 MB.
- The Windows image holds Visual Studio with the C++ tools, LLVM and CMake, and the macOS image holds CMake, Ninja, Go and Perl. Whether the suites need more than that shows only in their first run.
- A private repository's Linux and Windows runners have 2 processors and 8 GB of memory. Its macOS runners have 3 processors and 7 GB.
- Runner images: `ubuntu-26.04`, `windows-2025`, `macos-26`.
- Ubuntu packages for the build and the tests: `clang libclang-dev cmake ninja-build golang perl libssl-dev binutils pkg-config ripgrep iputils-ping`.
- Ubuntu packages for the Windows code: `gcc-mingw-w64-x86-64-posix g++-mingw-w64-x86-64-posix nasm`.
- Allowed licences: `MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-3-Clause`, `BSL-1.0`, `CDLA-Permissive-2.0`, `ISC`, `Unicode-3.0`, `Unlicense`, `Zlib`, `0BSD`. A crate with a choice of licences passes when one of them is on the list. Ryuzi's own crates have no licence field yet and are left out of this check.
- Tools and their SHA-256 for Linux on x86-64:

| Tool | Version | SHA-256 of the release file |
|---|---|---|
| cargo-deny | 0.22.3 | `f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c` |
| Gitleaks | 8.30.1 | `551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb` |
| zizmor | 1.34.0 | `00033f081cb32597a3b65c1eb127d463fa2ea3a568ff3f0c0a0b7eeb4c0fed50` |
| actionlint | 1.7.12 | `8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8` |
| jscpd | 5.4.4 | `14c45e3a679b358548d7c27b2c495bb24cd11bd2619b65cbe4dacffca9655941` |
| cargo-machete | 0.10.1 | `785d381985140ffa172246d82089adeb7f2eb9c774d961c48f77a4494023afb5` |

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Clippy finds nothing on Linux, macOS and in the Windows code | task | none | M | low | review |
| 1 | 02 The lock files hold no vulnerable or yanked version | task | none | XS | medium | review |
| 1 | 03 Tests that need a fast computer fail on two processors | bug | none | M | low | review |
| 1 | 04 A pull request gets one CI Gate over formatting, docs and the Linux tests | story | none | M | high | review |
| 1 | 12 Dependabot opens grouped version updates every Saturday | story | none | XS | low | review |
| 2 | 05 Clippy warnings and type errors in Windows code turn the CI Gate red | story | 01, 04 | S | medium | review |
| 2 | 08 A pull request that adds a secret turns the Security Gate red | story | 04 | M | high | review |
| 3 | 06 CI runs what a change needs, and checks main after each merge | story | 05 | M | medium | review |
| 4 | 07 The owner runs the Windows and macOS suites by hand, and one switch adds them to pull requests | story | 06 | M | medium | review |
| 4 | 09 A pull request that adds a vulnerable dependency turns the Security Gate red | story | 02, 06, 08 | M | medium | review |
| 5 | 10 A faulty or unsafe workflow file turns the Security Gate red | story | 07, 09 | S | medium | review |
| 6 | 11 CodeQL checks the code as soon as the repository is public | story | 10 | S | medium | review |
| 7 | 14 The repository's settings on GitHub allow only what the workflows need | task | 11 | XS | high | apply |
| 7 | 17 A pull request gets its CI answer within 10 minutes | story | 03, 07, 11 | M | medium | review |
| 8 | 18 Duplicated code, unused dependencies and overly complex functions turn the CI Gate red | story | 05, 17 | M | low | review |
| 9 | 13 Five faulty pull requests show both gates red on GitHub | task | 03, 11, 18 | S | medium | apply |
| 9 | 15 The first runs on main give the Windows failures and the real minutes | task | 07, 11, 12, 18 | S | medium | apply |
| 10 | 16 The public repository enforces both gates and scans for secrets | task | 14, 15 | S | high | apply |

10 waves; at most 5 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 04, 05 |
| R2 | 06 |
| R3 | 04 |
| R4 | 07 |
| R5 | 07 |
| R6 | 04, 07, 17 |
| R7 | 06 |
| R8 | 04 |
| R9 | 09 |
| R10 | 09 |
| R11 | 08 |
| R12 | 08 |
| R13 | 10 |
| R14 | 08 |
| R15 | 08 |
| R16 | 04, 08 |
| R17 | 04, 08, 11 |
| R18 | 12 |
| R19 | 01, 02, 03 |
| R20 | 14 |
| R21 | 11 |
| R22 | 16 |
| R23 | 16 |
| R24 | 16 |
| R25 | 17 |
| R26 | 18 |
| R27 | 18 |
| R28 | 18 |
| SC1 | 13 |
| SC2 | 13 |
| SC3 | 13 |
| SC4 | 15 |
| SC5 | 15 |
| SC6 | 15 |

## Risks and gates

- 04 and 08 decide what may reach `main` and what a workflow may do with the repository: risk high, and a person reviews each of them.
- 14 deletes three secrets that cannot be read back: risk high. The owner says for each that it may go.
- 13, 14, 15 and 16 change things on GitHub. An agent prepares them, and the owner carries them out or agrees to each step. 15 also needs the work of this set on `main`.
- 16 stays `draft`. It waits until the repository is public, which a later spec settles, and until the Windows and macOS suites passed once.
- Agent's call: the CI tickets 04 to 07 follow one another, and so do the Security tickets 08 to 11, because each changes the same workflow file.
- Agent's call: 17 and 18 were added on 2026-12-31, while the first tickets were being built. 17 follows 11, so that the workflow files are complete, and 18 follows 17, because both change `ci.yml`.
- Agent's call: the names of the jobs and of the environment variable that the gate reads are fixed in 04 and 08, because the later tickets build on them.
- Agent's call: a run of the Security workflow started by hand checks everything that the Saturday run checks, CodeQL included once the repository is public.
- The spec asks for the cleanup of `main` before the workflows. 01, 02 and 03 can go to `main` in a pull request of their own.

## Out of scope

- Opening the repository to the public, which gets a spec of its own.
- Fixing the failures that the first Windows and macOS runs show.
- The tests that are ignored by default.
- Building and publishing releases, which belongs to F15.
- Rules for commit messages and pull request titles.
