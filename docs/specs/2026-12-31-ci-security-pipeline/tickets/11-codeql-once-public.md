---
id: ci-security-pipeline/11
type: story
title: "CodeQL checks the code as soon as the repository is public"
status: done
blocked_by: [10]
covers: [R21, R17]
areas: [security/workflow]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 11: CodeQL checks the code as soon as the repository is public

## Outcome

The Security workflow holds a CodeQL job for the Rust code and the workflows. While the repository is private the job is skipped and "Security Gate" stays green. Once it is public, the job runs on each pull request and every Saturday, and the gate needs it. Demo path: a run while private shows the job as skipped. The first run after the opening shows its results on the Security page.

## Why

CodeQL is free for public repositories only, and nobody should have to remember to add it then. Spec: ci-security-pipeline R21, R17.

## Interfaces

Consumes (exists at this ticket's base):
- The job id `workflows` in `security.yml`, which runs actionlint 1.7.12 and zizmor 1.34.0 over every file in `.github/workflows` and fails on any finding (from 10)
- The classify script is told the event, the changed paths, the input of a run started by hand and the variable `CI_ALL_SYSTEMS`. It is also told whether the repository is private and whether the pull request comes from a fork. It prints `<job id>=true` or `<job id>=false` for each job (from 04)
Produces (exact, because 13, 14 and 15 build on it):
- The job id `codeql` in `security.yml`, with its output of `classify`; after this ticket `security.yml` is complete

## Acceptance criteria

- [ ] AC1 Given a private repository, classify says `false` for `codeql` for every event, and the gate is green when the job was skipped. Verify: tests of the classify and gate scripts.
- [ ] AC2 Given a public repository, classify says `true` for `codeql` for a pull request, a Saturday run and a run started by hand, and `false` for a push. Verify: tests of the classify script.
- [ ] AC3 Given a public repository and a skipped `codeql` job on a pull request, the gate is red. Verify: a test of the gate script.
- [ ] AC4 The job covers the languages `rust` and `actions`. It alone has `security-events: write` besides `contents: read`. Verify: the test that reads the workflow files.
- [ ] AC5 The check of 10 reports nothing for the changed file. Verify: its commands.

## Test seam

The classify and gate scripts, and the test that reads the workflow files. The analysis itself cannot run while the repository is private. The pull request says so.

## Edge cases to pin

- A pull request from a fork gets a token that cannot write. GitHub accepts CodeQL's results for it all the same.
- No answer about the repository's visibility counts as public, so that the job is not skipped by mistake.

## Scope

Owns: security/workflow.
Touches shared: `security.yml` and the classify script.
Out of scope: opening the repository, secret scanning and the ruleset (16).

## Open questions

None.
