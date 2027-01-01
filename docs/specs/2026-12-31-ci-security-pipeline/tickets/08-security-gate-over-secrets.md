---
id: ci-security-pipeline/08
type: story
title: "A pull request that adds a secret turns the Security Gate red"
status: done
blocked_by: [04]
covers: [R11, R12, R14, R15, R16, R17]
areas: [security/workflow, security/secret-rules]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 08: A pull request that adds a secret turns the Security Gate red

## Outcome

A pull request into `main` shows a second check named "Security Gate". It is red when the tree or a commit of the pull request holds a secret that nobody reviewed, and the log does not show the value. Demo path: add a made-up Google OAuth client secret to a file on a branch, open a draft pull request, and read the log of the job that failed.

## Why

The walking skeleton of the Security workflow. Secrets must be found before the repository is opened. Spec: ci-security-pipeline R11, R12, R14, R15, R16, R17, Policies in the repository.

## Interfaces

Consumes (exists at this ticket's base):
- The gate script reads the environment variable `NEEDS`, which holds `${{ toJSON(needs) }}`, exits 0 for green and 1 for red, and prints one line for each job that made it red. It names no job of its own, so that a second workflow can use it (from 04)
Produces (exact, because 09, 10 and 11 build on it):
- The workflow file `.github/workflows/security.yml` with the job ids `classify`, `secrets` and `security-gate`; the last one is shown as "Security Gate"
- The job `classify` of `security.yml` has one output for each other job, except the gate, by the rule of `ci.yml`
- One step that downloads a released program, compares its SHA-256 with the value kept in the workflow, and fails when they differ

## Acceptance criteria

- [ ] AC1 With `.gitleaks.toml`, Gitleaks 8.30.1 reports nothing for the tree at this ticket's head. Every accepted finding is listed by its value, except the client secret of the Antigravity adapter, which is accepted by rule and file. Verify: the command, before and after; the review compares the list with the findings of the first run.
- [ ] AC2 Given a made-up value that starts with `GOCSPX-` in a new file, the `secrets` job fails. Its output names the file and the rule and does not hold the value. Verify: the job's commands in a temporary clone, and a search for the value in the output.
- [ ] AC3 Given a branch whose first commit adds such a value and whose second commit removes it, the `secrets` job fails. Verify: the same, over the commits of the branch.
- [ ] AC4 Given text that names the prefix `GOCSPX-` without a value, as the spec does, the job does not report it. Verify: the job's commands at this ticket's head.
- [ ] AC5 The workflow starts on a pull request into `main`, on a push to `main`, every Saturday at 01:30 UTC, and by hand. The `secrets` job runs each time. Verify: a test that reads the workflow file, and a test of the classify script for each event.
- [ ] AC6 A release file whose SHA-256 differs from the one kept in the workflow makes the job fail before the program runs. Verify: the step's commands with a changed sum.
- [ ] AC7 "Security Gate" follows the rule that 04 pins for "CI Gate", with the same script. Verify: the test of 04 that reads the workflow file, extended to `security.yml`.
- [ ] AC8 In `security.yml`, every action is pinned to a full commit SHA with its version in a comment, the token has only `contents: read`, and neither a repository secret nor `pull_request_target` appears. Verify: actionlint 1.7.12 exits 0, and the test that reads the file.

## Test seam

The commands of the `secrets` job against temporary clones with planted, made-up values, and the scripts of 04.

## Edge cases to pin

- A planted value in a test of this ticket would be found in the tree. The test builds it from two parts.
- A run on `main`, a Saturday run and a run by hand have no commits of a pull request and read the tree only.
- A pull request of Dependabot has no secret to use, and needs none.

## Scope

Owns: security/workflow, security/secret-rules.
Touches shared: the classify script and the test that reads the workflow files.
Out of scope: dependencies (09), the check of workflow files (10), CodeQL (11), the old history of `main`, and removing the client secret from the Antigravity adapter.

## Hints (may be stale)

The first run over the tree gave 23 findings with the default rules, in tests, recorded fixtures and research registers. Gitleaks hides values with `--redact`. The engine already knows the prefix in its own secret detection (`crates/ryuzi-engine/src/domain/secret.rs`), and one discovery fixture holds text that starts with it.

## Open questions

None.
