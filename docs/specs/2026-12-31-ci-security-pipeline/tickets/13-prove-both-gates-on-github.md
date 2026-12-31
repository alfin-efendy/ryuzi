---
id: ci-security-pipeline/13
type: task
title: "Five faulty pull requests show both gates red on GitHub"
status: ready-for-agent
blocked_by: [03, 11, 18]
covers: [SC1, SC2, SC3]
areas: [proof/gates]
size: S
risk: medium
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Five faulty pull requests show both gates red on GitHub

## Outcome

The owner has seen each gate turn red for the fault it stands for, and green without one, on GitHub and not only in a test. The faulty pull requests are closed and their branches are gone.

## Why

A gate that was never seen red may not work. Spec: ci-security-pipeline SC1, SC2, SC3, Testing decisions.

## Interfaces

Consumes (exists at this ticket's base):
- The job id `codeql` in `security.yml`, with its output of `classify`; after this ticket `security.yml` is complete (from 11)
- The job id `dependencies` in `security.yml`, with its output of `classify` (from 09)
- The job ids `windows-suite` and `macos-suite` in `ci.yml`, each with its output of `classify` (from 07)
- The full default lane of the root passes on Linux with 2 processors and 8 GB of memory, run after run (from 03)
- A pull request into `main` with the work of this set, whose own run is the case without a fault.
Produces: nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The pull request of this set shows "CI Gate" and "Security Gate" green. The Windows and macOS suites and CodeQL are skipped in it. Verify: a link to both runs.
- [ ] AC2 "CI Gate" is red for three draft pull requests with one fault each: a test that fails on Linux, a type error inside a `#[cfg(windows)]` item, and an unused function. In each run the job that stands for the fault failed. Verify: a link to each run, with the job's name.
- [ ] AC3 "Security Gate" is red for a draft pull request that adds a made-up Google OAuth client secret, and the value is nowhere in the run's log. Verify: a link to the run, and a search for the value in its downloaded log.
- [ ] AC4 "Security Gate" is red for a draft pull request that puts `serde_json` 1.0.154 back into the root's lock file, and the log names an advisory. Verify: a link to the run, and the line.
- [ ] AC5 The five pull requests are closed without a merge and their branches are deleted. Verify: `gh pr list --state closed` and `gh api` for the branches.

## Test seam

GitHub itself: a commit goes in, and the two gates come out.

## Edge cases to pin

- The runs count against the month's minutes. A run is cancelled by hand once the job that matters has failed and the gate has answered, and the other workflow's run is cancelled at once.
- The made-up secret is invented for this purpose and was never valid.

## Scope

Owns: proof/gates.
Touches shared: none. No file of the repository changes.
Out of scope: a repair of a gate that stays green, which goes back to the ticket that built it.

## Open questions

None.
