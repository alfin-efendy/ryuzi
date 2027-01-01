---
id: ci-security-pipeline/10
type: story
title: "A faulty or unsafe workflow file turns the Security Gate red"
status: done
blocked_by: [07, 09]
covers: [R13]
areas: [security/workflow]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 10: A faulty or unsafe workflow file turns the Security Gate red

## Outcome

A pull request with a workflow file that has an error or an unsafe pattern turns "Security Gate" red. Demo path: replace the SHA of one action by a tag on a branch, open a draft pull request, and read what the job names.

## Why

The workflows run code with access to the repository, so they are checked like code. Spec: ci-security-pipeline R13.

## Interfaces

Consumes (exists at this ticket's base):
- The job ids `windows-suite` and `macos-suite` in `ci.yml`, each with its output of `classify` (from 07)
- The job id `dependencies` in `security.yml`, with its output of `classify` (from 09)
- One step that downloads a released program, compares its SHA-256 with the value kept in the workflow, and fails when they differ (from 08)
Produces (exact, because 11 builds on it):
- The job id `workflows` in `security.yml`, which runs actionlint 1.7.12 and zizmor 1.34.0 over every file in `.github/workflows` and fails on any finding

## Acceptance criteria

- [ ] AC1 At this ticket's head, actionlint 1.7.12 and zizmor 1.34.0 report nothing for `ci.yml` and `security.yml`. Verify: both commands, before and after.
- [ ] AC2 Given a workflow file with an expression that names an unknown context, the job fails and actionlint names the line. Verify: the job's commands with such a file.
- [ ] AC3 Given a workflow file with an action pinned to a tag, the job fails and zizmor names the line. Verify: the job's commands with such a file.
- [ ] AC4 A finding of one program does not keep the other from running. Verify: the job's commands with both faults, and both in the output.
- [ ] AC5 classify says `true` for `workflows` for every event of the Security workflow. Verify: tests of the classify script.

## Test seam

The commands of the `workflows` job against files with one planted fault each.

## Edge cases to pin

- A composite action in the repository, if a ticket before this one made one, is checked too.
- A finding is repaired in the workflow. A finding that cannot be repaired is accepted at its line, with the reason beside it.

## Scope

Owns: security/workflow.
Touches shared: `security.yml`, `ci.yml` where a finding needs a repair, and the classify script.
Out of scope: CodeQL's own check of the workflows (11).

## Open questions

None.
