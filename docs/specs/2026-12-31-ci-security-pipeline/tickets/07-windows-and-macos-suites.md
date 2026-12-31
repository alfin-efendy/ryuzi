---
id: ci-security-pipeline/07
type: story
title: "The owner runs the Windows and macOS suites by hand, and one switch adds them to pull requests"
status: done
blocked_by: [06]
covers: [R4, R5, R6]
areas: [ci/workflow, ci/gate-scripts]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 07: The owner runs the Windows and macOS suites by hand, and one switch adds them to pull requests

## Outcome

The owner starts the full default lane on Windows, on macOS or on both, for any branch, and reads the failures in the log. With the repository variable `CI_ALL_SYSTEMS` set to `true`, each pull request that runs the Linux suite needs both of them too. Demo path, once the workflow is on `main`: `gh workflow run ci.yml -f systems=windows --ref main`, and look at the run.

## Why

While the repository is private, its minutes do not cover these suites on each pull request. Spec: ci-security-pipeline R4, R5, R6.

## Interfaces

Consumes (exists at this ticket's base):
- `tools/test/test.ps1`, which finds Visual Studio and passes its arguments to `cargo test --locked` (existing).
- One function or command that gives the changed paths of a run, with the old and the new path of a moved file. When the commit to compare with is missing, is no ancestor or is all zeros, it says that every job has to run (from 06)
- Clippy without warnings on macOS for the root workspace (from 01)
Produces (exact, because 13 and 15 build on it):
- The input `systems` of a run started by hand, with the values `windows`, `macos` and `both`
- The job ids `windows-suite` and `macos-suite` in `ci.yml`, each with its output of `classify`

## Acceptance criteria

- [ ] AC1 Given a run started by hand, classify says `true` only for `windows-suite` with `windows`, only for `macos-suite` with `macos`, and for both with `both`. It says `false` for every other job. Verify: one test of the classify script for each value.
- [ ] AC2 Given `CI_ALL_SYSTEMS` with the value `true`, classify says `true` for both suites for a pull request that runs `linux-suite`, and `false` for one that changes only `docs/specs/`. Verify: tests of the classify script.
- [ ] AC3 Given the variable unset, empty or with any other value, classify says `false` for both suites for a pull request. Verify: tests of the classify script.
- [ ] AC4 Given a pull request from a fork of a public repository, classify says `true` for both suites when `linux-suite` runs, whatever the variable holds. Verify: a test of the classify script.
- [ ] AC5 Given a push to `main`, classify says `false` for both suites, also when the variable is `true`. Verify: a test of the classify script.
- [ ] AC6 The `windows-suite` job runs `tools/test/test.ps1 --no-fail-fast` and the tests of `tools/conpty-capture`, on `windows-2025`. The second step also runs when the first failed, and a failure in either fails the job. Verify: a test that reads the workflow file, and the first run in 15.
- [ ] AC7 The `macos-suite` job runs `tools/test/test.sh --no-fail-fast` and then `cargo clippy --all-targets --locked -- -D warnings` for the root workspace, on `macos-26`. Clippy also runs when a test failed, and a failure in either fails the job. Verify: the commands on a Mac, and a test that reads the workflow file.
- [ ] AC8 Both jobs have a time limit of 120 minutes. Verify: the test that reads the workflow file.
- [ ] AC9 `CONTRIBUTING.md` says how to start the suites for a branch, and that code for macOS alone needs such a run while the repository is private. Verify: a review of the text, and `make docs-check` exits 0.

## Test seam

The classify script, and the test that reads the workflow file. The jobs themselves first run in 15, because GitHub offers a run by hand only for a workflow on `main`.

## Edge cases to pin

- No step repeats a test, and no step leaves one out that the default lane runs (R6).
- The home folder of a Windows runner lies on another drive than the checkout. The suite refuses a test root inside the home folder.

## Scope

Owns: ci/workflow, ci/gate-scripts.
Touches shared: `ci.yml`, the classify script and `CONTRIBUTING.md`.
Out of scope: setting the variable (16), the first runs (15), and fixing what they show.

## Open questions

None.
