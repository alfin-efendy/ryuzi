---
id: ci-security-pipeline/15
type: task
title: "The first runs on main give the Windows failures and the real minutes"
status: ready-for-agent
blocked_by: [07, 11, 12, 18]
covers: [SC4, SC5, SC6]
areas: [proof/first-runs]
size: S
risk: medium
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: The first runs on main give the Windows failures and the real minutes

## Outcome

The owner has the list of tests that fail on Windows and on macOS for the present `main`, and knows how many minutes a pull request really uses.

## Why

No such list exists, and nobody has seen a run with the caches of `main` yet. Spec: ci-security-pipeline SC4, SC5, SC6, Rollout steps 2 and 5.

## Interfaces

Consumes (exists at this ticket's base):
- The input `systems` of a run started by hand, with the values `windows`, `macos` and `both` (from 07)
- The job id `codeql` in `security.yml`, with its output of `classify`; after this ticket `security.yml` is complete (from 11)
- `.github/dependabot.yml` as 12 wrote it.
- The work of this set on `main`, merged by the owner. GitHub offers a run by hand, the Saturday run and Dependabot only then.
Produces: nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 A Windows run and a macOS run on `main` ended before their time limit, and `research/first-runs.md` in the spec's folder names each failing test with the first line of its failure, or says that none failed. Verify: a link to each run, and its count of failures against the file.
- [ ] AC2 `research/first-runs.md` holds the billed minutes of each job of the first pull request with a code change that ran with the caches of `main`, over both workflows, and their sum beside the limit of 100. Verify: the numbers against the usage that GitHub shows for the two runs.
- [ ] AC3 The file says whether the caches of `main` were found and how large they are together. Verify: `gh cache list` and the runs' logs.
- [ ] AC4 The first Saturday run of the Security workflow and the first Dependabot run took place, or the file names their error. Verify: `gh run list --workflow security.yml --event schedule` and the Dependabot page.
- [ ] AC5 With a sum above 100 the owner has chosen between a paid plan and fewer checks, and the choice is in the file. Verify: the owner's words in the run's notes.
- [ ] AC6 The file holds the time from the start of the run to the end of "CI Gate" and of "Security Gate". It does so for three pull request runs in a row with a code change and with the caches of `main`. Each is at most 10 minutes. Above that, SC6 stays open, the file names the slowest job, and splitting it further is a ticket of its own. Verify: the times against the runs' pages.

## Test seam

GitHub itself. The document is checked with `make docs-check`.

## Edge cases to pin

- A suite reaches its limit of 120 minutes. It is then split into several jobs as a change of its own, and started again.
- One macOS run can use more than half of the month's minutes. The Windows run comes first, and the owner agrees to the macOS run after seeing what is left.
- A failing test is written down as it is. Its repair is separate work and is not done here.

## Scope

Owns: proof/first-runs.
Touches shared: the spec's `research/` folder (one new file).
Out of scope: fixing a failing test, and setting `CI_ALL_SYSTEMS` (16).

## Open questions

None.
