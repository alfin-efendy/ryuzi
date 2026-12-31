---
id: ci-security-pipeline/05
type: story
title: "Clippy warnings and type errors in Windows code turn the CI Gate red"
status: done
blocked_by: [01, 04]
covers: [R1]
areas: [ci/workflow]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 05: Clippy warnings and type errors in Windows code turn the CI Gate red

## Outcome

A pull request that adds a Clippy warning, or a type error that only the Windows code has, turns "CI Gate" red. Demo path: add an unused function to the engine on a branch, open a draft pull request into `main`, and look at the job that failed.

## Why

ADR 0011 asks for Clippy without warnings, and the Windows code is otherwise compiled by nobody before a merge. Spec: ci-security-pipeline R1.

## Interfaces

Consumes (exists at this ticket's base):
- Clippy without warnings on Linux for the root workspace and for each package under `tools/` (from 01)
- Clippy without warnings for `x86_64-pc-windows-gnu` for the root workspace and for each package under `tools/` (from 01)
- The workflow file `.github/workflows/ci.yml` with the job ids `classify`, `checks`, `linux-suite` and `ci-gate`; the last one is shown as "CI Gate" (from 04)
- The job `classify` has one output for each other job, except the gate. The output has the job's id as its name, and its value is exactly `true` or `false` (from 04)
Produces (exact, because 06 builds on it):
- The job ids `lint` and `windows-code` in `ci.yml`, each with its output of `classify`

## Acceptance criteria

- [ ] AC1 The `lint` job runs `cargo clippy --all-targets --locked -- -D warnings` for the root workspace and for each of the six packages under `tools/`. An unused function in the engine or in `tools/spell-peer` makes it fail. Verify: the job's commands, run with and without such a function.
- [ ] AC2 The `windows-code` job runs the same command with `--target x86_64-pc-windows-gnu` for the root workspace and for the six packages, on a Linux runner. A type error inside a `#[cfg(windows)]` item makes it fail, while `lint` stays green. Verify: the job's commands in an Ubuntu 26.04 container with the packages of the epic, run with and without such an error.
- [ ] AC3 The `lint` job runs the tests of the classify and gate scripts. A failing test there fails the job. Verify: the command, run with and without a broken expectation.
- [ ] AC4 For a pull request, the classify script says `true` for `lint` and `windows-code`. Verify: a test of the classify script.
- [ ] AC5 `CONTRIBUTING.md` names both Clippy commands beside the other checks. Verify: a review of the text, and `make docs-check` exits 0.

## Test seam

The commands of the two jobs, and the tests of the scripts from 04.

## Edge cases to pin

- One package with a warning does not keep the others from being checked, so that one run names every fault.

## Scope

Owns: ci/workflow.
Touches shared: `ci.yml`, the classify script and `CONTRIBUTING.md`.
Out of scope: removing warnings (01), and Clippy on a Mac (07).

## Open questions

None.
