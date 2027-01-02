---
id: ci-security-pipeline/16
type: task
title: "The public repository enforces both gates and scans for secrets"
status: draft
blocked_by: [14, 15]
covers: [R22, R23, R24]
areas: [settings/public]
size: S
risk: high
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The public repository enforces both gates and scans for secrets

## Outcome

On the public repository nobody can merge into `main` without a pull request and two green gates. GitHub scans for secrets and blocks a push that holds one. Every pull request with a code change runs the Windows suite, and the macOS suite once GitHub has enough runners for it.

## Why

These settings are free only for a public repository. Spec: ci-security-pipeline R22, R23, R24, Rollout step 6.

## Interfaces

Consumes (exists at this ticket's base):
- The settings that 14 made.
- The first results of the Windows and macOS suites, in `research/first-runs.md` of 15.
Produces: nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 A ruleset on `main` requires a pull request, "CI Gate" and "Security Gate", and refuses a force push and the deletion of the branch. It stopped requiring an up-to-date branch only after a push to `main` had run the tests. Verify: `gh api` for the ruleset, a link to a run of CI on `main` with its tests, and a direct push of an empty commit that GitHub refuses.
- [ ] AC2 Secret scanning, push protection and private vulnerability reporting are on. Verify: `gh api` for the repository, before and after.
- [ ] AC3 The Windows and macOS suites passed on `main` at least once, the two tests of R24 are repaired, and only then `CI_ALL_SYSTEMS` was set to `windows`. Verify: links to the green runs and to the repair, and `gh variable list`.
- [ ] AC4 The next pull request with a code change runs the Windows suite and CodeQL, and "CI Gate" and "Security Gate" need them. Verify: a link to its runs.
- [ ] AC5 Each macOS job of three runs on three different days got a runner, and only then `CI_ALL_SYSTEMS` was set to `true`. Verify: links to the runs, and `gh variable list`.
- [ ] AC6 Until `CI_ALL_SYSTEMS` is `true`, GitHub runs the macOS suite on `main` once a day, with no other job than Classify and the gate. The schedule is removed when the variable becomes `true`. Verify: the tests of the CI scripts, a link to the first run that the schedule started, and `ci.yml` without the schedule after the switch.

## Test seam

AC6: the tests of `tools/ci/classify.mjs` and of the workflow files. The rest has no test: settings of a hosted service, read back with `gh api`.

## Scope

Owns: settings/public.
Touches shared: ci/workflow (`.github/workflows/ci.yml`) and ci/gate-scripts (`tools/ci/classify.mjs`), for AC6 only.
Out of scope: opening the repository, which has a spec of its own.

## Open questions

- AC5 waits until GitHub has enough macOS runners. The daily run of AC6 starts before that.
