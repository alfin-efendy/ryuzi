---
id: ci-security-pipeline/17
type: story
title: "A pull request gets its CI answer within 10 minutes"
status: done
blocked_by: [03, 07, 11]
covers: [R25, R6]
areas: [ci/workflow]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 17: A pull request gets its CI answer within 10 minutes

## Outcome

The Linux suite runs as several jobs side by side, each with as many test threads as its tests gain from. "CI Gate" answers at most 10 minutes after the run of a pull request starts, once the caches of `main` are there. Demo path: open the Actions page of a pull request and read the time between the start of the run and the end of "CI Gate".

## Why

The first run on GitHub took 35 minutes, 30 of them in one job that mostly waited. Spec: ci-security-pipeline R25, R6, SC6.

## Interfaces

Consumes (exists at this ticket's base):
- The full default lane of the root passes on Linux with 2 processors and 8 GB of memory, run after run (from 03)
- The job ids `windows-suite` and `macos-suite` in `ci.yml`, each with its output of `classify` (from 07)
- The job id `codeql` in `security.yml`, with its output of `classify`; after this ticket `security.yml` is complete (from 11)
- The job id `linux-suite` in `ci.yml`. It has an output of `classify` and a build cache, and its last test step runs the tests of the five tools.
Produces (exact, because 18 builds on it):
- The jobs of the Linux suite in `ci.yml`. The job ids `lint`, `windows-code` and `checks` and their steps stay as they were

## Acceptance criteria

- [ ] AC1 The Linux suite consists of several jobs. Each test program of the root's default lane runs in exactly one of them, and so does each of the five tools' tests. Verify: a test in `tools/ci/test/` that compares what the jobs select with the programs that `cargo metadata` names, the job for the rest included. It fails when a program runs in no job or in two.
- [ ] AC2 Given a new file `new_program.rs` in `apps/cli/tests` that no job names, its tests run in one of the jobs. Verify: the command of that job with such a file.
- [ ] AC3 The jobs together run as many tests as `./tools/test/test.sh --no-fail-fast` and ignore the same ones. Verify: the counts of both in an Ubuntu 26.04 container.
- [ ] AC4 The commands of each job take at most 9 minutes in a container with 2 processors and 8 GB of memory on the team's server. This includes compiling, with the dependencies built before. Three runs of each job in a row pass. Verify: the times and results of these runs.
- [ ] AC5 "CI Gate" is red when any job of the Linux suite failed or was cancelled. It is also red when one was skipped and `classify` did not say `false` for it. Verify: tests of the classify and gate scripts, and the test that reads the workflow files.
- [ ] AC6 On a push to `main` the jobs only compile. They leave the caches that the jobs of a pull request read, and all caches of the workflow together stay below 10 GB. Verify: the workflow test for the first, and the measured sizes for the second.
- [ ] AC7 `CONTRIBUTING.md` still names one command for the whole suite, and says how to run what one job runs. Verify: a review of the text, and `make docs-check` exits 0.
- [ ] AC8 The report gives the time of the commands of `lint` and `windows-code` in the same container, with the dependencies built before. One that takes more than 9 minutes is split as well. Verify: the times.

## Test seam

The commands of the jobs in a container that stands for a GitHub runner, and the tests of the CI scripts. The 10 minutes themselves show on GitHub only (15).

## Edge cases to pin

- A test depends on other tests running beside it, or on being alone. It fails with more threads. That is a fault of the test, which is repaired and not left out (R6). A lower number of threads for its program is allowed only with the cause written beside it.
- Building one package alone can select other features of a dependency than building the workspace does. The cached dependencies then do not fit, and the job builds them again.
- A failing test in one job does not cancel the others, so that one run names every failing test.

## Scope

Owns: ci/workflow.
Touches shared: `ci.yml`, the classify script and its tests, `tools/test/test.sh` only if a job needs an argument it cannot pass today, and `CONTRIBUTING.md`.
Out of scope: the Windows and macOS suites, a larger or an own runner, and making a slow test faster.

## Open questions

None.
