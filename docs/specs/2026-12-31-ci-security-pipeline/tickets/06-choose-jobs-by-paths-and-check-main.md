---
id: ci-security-pipeline/06
type: story
title: "CI runs what a change needs, and checks main after each merge"
status: done
blocked_by: [05]
covers: [R2, R7]
areas: [ci/workflow, ci/gate-scripts]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 06: CI runs what a change needs, and checks main after each merge

## Outcome

A pull request that only changes specs gets its answer from the formatting check and `make docs-check` alone. A push to `main` is linted and compiled, and leaves the build caches that the next pull requests read. Demo path: open a draft pull request that changes one file under `docs/specs/`, and see the suite and Clippy jobs skipped while "CI Gate" is green.

## Why

The month's minutes are limited, and a change to a spec cannot break the build. Spec: ci-security-pipeline R2, R7, and the first edge cases of Behaviour, edge cases and errors.

## Interfaces

Consumes (exists at this ticket's base):
- The classify script is told the event, the changed paths, the input of a run started by hand and the variable `CI_ALL_SYSTEMS`. It is also told whether the repository is private and whether the pull request comes from a fork. It prints `<job id>=true` or `<job id>=false` for each job (from 04)
- The job ids `lint` and `windows-code` in `ci.yml`, each with its output of `classify` (from 05)
Produces (exact, because 07 and 09 build on it):
- One function or command that gives the changed paths of a run, with the old and the new path of a moved file. When the commit to compare with is missing, is no ancestor or is all zeros, it says that every job has to run

## Acceptance criteria

- [ ] AC1 Given a pull request whose changed paths all lie under `docs/specs/`, classify says `true` for `checks` and `false` for `lint`, `windows-code` and `linux-suite`. Verify: a test of the classify script in a temporary git repository.
- [ ] AC2 Given a pull request that moves a file from `crates/` to `docs/specs/`, one that changes `docs/adr/`, one that changes only a workflow file, and one that changes a spec and one other file, classify says `true` for all four jobs. Verify: one test for each case.
- [ ] AC3 Given a commit to compare with that is missing, that is no ancestor, or that is all zeros, classify says `true` for every job of R1. Verify: one test for each case.
- [ ] AC4 Given a push to `main`, classify says `true` for `checks`, `lint`, `windows-code` and `linux-suite`, also when only files under `docs/specs/` changed. Verify: a test of the classify script.
- [ ] AC5 On a push to `main` the `linux-suite` job compiles every test program of the root and of the five tool packages and runs none. A test that does not compile makes it fail. Verify: the job's commands for that event, run with and without such a test.
- [ ] AC6 A push to `main` saves the build caches of `lint`, `windows-code` and `linux-suite`, and a pull request restores them. Verify: a test that reads the workflow file. The first run on `main` shows the rest, in 15.

## Test seam

The classify script against small git repositories that the test makes in a temporary folder.

## Edge cases to pin

- A file name with a space or a character outside ASCII.
- A pull request with no changed path at all runs everything.
- A folder whose name only starts with `specs`, beside `docs/specs/`, does not count as `docs/specs/`.
- The caches of all jobs together stay below 10 GB.

## Scope

Owns: ci/workflow, ci/gate-scripts.
Touches shared: `ci.yml` and the classify script.
Out of scope: the suites on the other systems (07), and the classifier of the Security workflow (08, 09).

## Hints (may be stale)

`git diff --name-only` hides the old path of a moved file unless `--no-renames` is given. The checkout needs enough history for the comparison. A cache that a pull request saves can be restored by that pull request only, so `main` never reads it.

## Open questions

None.
