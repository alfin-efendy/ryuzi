---
id: ci-security-pipeline/04
type: story
title: "A pull request gets one CI Gate over formatting, docs and the Linux tests"
status: done
blocked_by: []
covers: [R1, R3, R6, R8, R16, R17]
areas: [ci/workflow, ci/gate-scripts, toolchain-pin]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 04: A pull request gets one CI Gate over formatting, docs and the Linux tests

## Outcome

A pull request into `main` shows one check named "CI Gate". It is green when the formatting, `make docs-check`, the full default lane on Linux and the tests of the tools passed, and red otherwise. Demo path: open a draft pull request into `main` that holds this workflow, and look at its checks.

## Why

The walking skeleton of the pipeline: one path from a pull request to one gate. Spec: ci-security-pipeline R1, R3, R6, R8, R16, R17, Workflows and jobs.

## Interfaces

Consumes (exists at this ticket's base):
- `tools/test/test.sh`, which passes its arguments to `cargo test --locked` and sets `RYUZI_TEST_ROOT` (existing).
- `make docs-check` (existing).
Produces (exact, because 05 to 11 build on it):
- The workflow file `.github/workflows/ci.yml` with the job ids `classify`, `checks`, `linux-suite` and `ci-gate`; the last one is shown as "CI Gate"
- The job `classify` has one output for each other job, except the gate. The output has the job's id as its name, and its value is exactly `true` or `false`
- The gate script reads the environment variable `NEEDS`, which holds `${{ toJSON(needs) }}`, exits 0 for green and 1 for red, and prints one line for each job that made it red. It names no job of its own, so that a second workflow can use it
- The classify script is told the event, the changed paths, the input of a run started by hand and the variable `CI_ALL_SYSTEMS`. It is also told whether the repository is private and whether the pull request comes from a fork. It prints `<job id>=true` or `<job id>=false` for each job
- The jobs of each workflow stand in a list of their own, so that a ticket for the Security workflow changes no line of the list for CI
- `rust-toolchain.toml` at the root, with the channel `1.101.0` and the components `rustfmt` and `clippy`

## Acceptance criteria

- [ ] AC1 Given the results of the needed jobs, the gate script is green only when each job succeeded, or was skipped while its output is exactly `false`. It is red for a job that failed, for a cancelled one, for a skipped one whose output is `true`, empty, missing or any other text, for a job without an output, and when `classify` itself did not succeed. Verify: tests of the gate script, one for each case.
- [ ] AC2 Every job of `ci.yml` except `classify` and `ci-gate` is in the gate's `needs` and has an output of `classify`. Verify: a test that reads the workflow file and fails when a job is added to the file alone.
- [ ] AC3 Given a pull request, the classify script says `true` for `checks` and `linux-suite`. Verify: a test of the classify script.
- [ ] AC4 The `checks` job runs `cargo fmt --check` for the root workspace and for each of the six packages under `tools/`, and `make docs-check`. A badly formatted line in `tools/spell-peer` makes it fail. Verify: the job's commands, run with and without such a line.
- [ ] AC5 The `linux-suite` job runs `tools/test/test.sh --no-fail-fast` and the tests of `clipboard-stand-in`, `docs-check`, `mcp-peer`, `mock-provider` and `spell-peer`. A failing test in any of them fails the job. Verify: the job's commands, run in an Ubuntu 26.04 container as a user without root rights, or on GitHub.
- [ ] AC6 In the root folder and in `tools/docs-check`, `rustup show active-toolchain` names 1.101.0 and `rust-toolchain.toml` as its source. Verify: the command, before and after.
- [ ] AC7 In `ci.yml`, every action is pinned to a full commit SHA with its version in a comment, the token has only `contents: read`, and neither a repository secret nor `pull_request_target` appears. Verify: actionlint 1.7.12 exits 0, and a test that reads the file.
- [ ] AC8 A new push to a pull request cancels the older run. `linux-suite` has the time limit that the spec gives it, and every other job has 60 minutes. Verify: the same test that reads the file.
- [ ] AC9 `CONTRIBUTING.md` says which checks a pull request gets and which commands run the same checks on a developer's computer. Verify: a review of the text, and `make docs-check` exits 0.

## Test seam

The gate and classify scripts as programs: environment and arguments in, printed lines and exit code out. Their tests run on a developer's computer without a network.

## Edge cases to pin

- `mcp-peer` needs `RYUZI_TEST_ROOT` to name an existing directory, also outside `tools/test/test.sh`.
- The root's tests build programs from `tools/` into the target folders of those packages.
- The runner image holds an older Rust, so rustup downloads 1.101.0.
- The gate also runs when a needed job failed or was cancelled.

## Scope

Owns: ci/workflow, ci/gate-scripts, toolchain-pin.
Touches shared: `CONTRIBUTING.md` (one new section).
Out of scope: Clippy (05), the choice by changed paths and the run on `main` (06), the Windows and macOS suites (07), the Security workflow (08).

## Hints (may be stale)

`tools/implementation-workflow` holds `.mjs` scripts with tests for `node --test`, and Node is on every runner image. In the medicore repository the gate is `scripts/check-ci-sharding.mjs`; only its rule for skipped jobs fits here.

## Open questions

None.
