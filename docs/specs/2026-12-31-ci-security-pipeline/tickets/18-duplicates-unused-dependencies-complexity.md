---
id: ci-security-pipeline/18
type: story
title: "Duplicated code, unused dependencies and overly complex functions turn the CI Gate red"
status: done
blocked_by: [05, 17]
covers: [R26, R27, R28]
areas: [ci/workflow, clippy/complexity]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 18: Duplicated code, unused dependencies and overly complex functions turn the CI Gate red

## Outcome

A pull request turns "CI Gate" red in three more cases. It brings the duplicated lines of the product code above 1%. It names a dependency that no code uses. It adds a function with a cognitive complexity above 25, or brings an existing one above it. Demo path: add `itoa = "1"` to the dependencies of `apps/cli` on a branch and update `Cargo.lock`. Open a draft pull request into `main`, and read which job failed and what it names.

## Why

None of these faults stops the build, so they pass unseen in a large change. The most complex function of today has the number 158. Spec: ci-security-pipeline R26, R27, R28.

## Interfaces

Consumes (exists at this ticket's base):
- The job ids `lint` and `windows-code` in `ci.yml`, each with its output of `classify` (from 05)
- The jobs of the Linux suite in `ci.yml`. The job ids `lint`, `windows-code` and `checks` and their steps stay as they were (from 17)
Produces: nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The `lint` job runs jscpd 5.4.4 over the Rust files under `apps`, `crates` and `tools`, without `tests/` folders, `tests.rs` and `*_tests.rs`. Test modules inside a product file stay in. A copy has at least 5 lines and 70 tokens, and comments do not count (mode `weak`). It exits 0 at this ticket's head. Verify: the job's command, with its count of files and its share.
- [ ] AC2 Given copies that bring the share of duplicated lines above 1%, the job fails and its log names both places of each copy. Verify: the job's command in a temporary clone with such copies.
- [ ] AC3 The `lint` job runs cargo-machete 0.10.1 over the root and the six packages under `tools/`, and it exits 0 at this ticket's head. Verify: the job's command.
- [ ] AC4 Given `itoa = "1"` added to the dependencies of `apps/cli`, the job fails and names the package and the dependency. The same holds for `tools/docs-check`. Verify: the job's command in a temporary clone, once for each package and with its `Cargo.lock` updated.
- [ ] AC5 Given a new function with a cognitive complexity above 25, the job `lint` fails and Clippy names the function and its number. This holds for the engine, the cli and `tools/spell-peer`. Given one inside a `#[cfg(windows)]` item, the job `windows-code` fails. Given one in a test, no job fails. The limit is therefore switched on only in Clippy commands without `--all-targets`, and both jobs get such a command for each package under `tools/`. Verify: the jobs' commands with each of these.
- [ ] AC6 Each function of the product code that is above 25 at this ticket's base carries `#[expect(clippy::cognitive_complexity, reason = "...")]`. The Clippy commands of the jobs `lint`, `windows-code` and `macos-suite` exit 0 at this ticket's head. Verify: the commands of the first two in an Ubuntu 26.04 container, and that of the third on a Mac.
- [ ] AC7 Given a mark on a function of 25 or less, the job that compiles it fails and says that the expectation is unfulfilled. Verify: the command of `lint`, and that of `windows-code` for a function inside a `#[cfg(windows)]` item.
- [ ] AC8 A finding of one check keeps no other check of the job from running. Verify: the job's commands with a copy, an unused dependency and a complex function, and all three in the output.
- [ ] AC9 `CONTRIBUTING.md` names the three checks with their commands. It also says what to do about a copy that is right as it is, about a dependency that is used all the same, and when a new mark is acceptable. Verify: a review of the text, and `make docs-check` exits 0.

## Test seam

The commands of the two jobs against a tree with one planted fault each. The full test suite is the guard that the marks changed no behaviour.

## Edge cases to pin

- cargo-machete 0.10.1 says "error when handling" for a manifest that it cannot read, and still exits 0. The job fails then.
- jscpd finds no file at all, for example after a folder was renamed. The job fails then.
- Only a build script or a macro uses a dependency. It is listed under `[package.metadata.cargo-machete]` of its package, with the reason beside it.
- The limit of 25 is written down in the repository, so that a new Clippy with another default changes nothing.
- A marked function is compiled with and without the engine's feature `testing`, and for three systems. Its mark is fulfilled in each of these builds. Where code for one system makes the number differ, the mark is a `cfg_attr` for the systems where the function is above 25.

## Scope

Owns: ci/workflow, clippy/complexity.
Touches shared: `ci.yml`, its test in `tools/ci/test/`, `CONTRIBUTING.md`, one settings file for each of jscpd and Clippy at the root, and the marks above 38 functions (37 in the root workspace, 1 in `tools/conpty-capture`). No other line of the product code changes.
Out of scope: removing the 170 copies that exist today, copies in test code, and making a marked function simpler.

## Open questions

None.
