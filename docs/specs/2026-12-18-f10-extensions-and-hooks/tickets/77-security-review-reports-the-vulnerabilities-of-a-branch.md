---
id: f10-extensions-and-hooks/77
type: story
title: "/security-review reports the vulnerabilities of a branch"
status: ready-for-agent
blocked_by: [17, 25]
covers: [R42]
areas: [skills/security-review]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 77: /security-review reports the vulnerabilities of a branch

## Outcome

`/security-review` reads the changes of the current branch and answers with a report of the vulnerabilities that they bring in. Demo path: on a branch that adds a shell command built from user input, type `/security-review` and read the finding.

## Why

Ryuzi has no `/security-review`. Spec: f10-extensions-and-hooks R42, ADR 0109. What the reference does, by static reading of 2.1.337 (chunk-apeq4vjx.js, `lgs` and `QYn`):

- It is a built-in prompt command, not a bundled skill: it is in `slash_commands` and not in `skills` of `system/init` (`tests/fixtures/background/batch-command-print.json`), and the Model is offered it too (evidence `003cce8b-ee2d-4a34-be96-5b1dbca93e74`).
- Its body holds the output of `git status`, of `git diff --name-only origin/HEAD...`, of `git log --no-decorate origin/HEAD...` and of `git diff origin/HEAD...`. It may use a few read-only git commands, Read, Glob, Grep and the Agent tool without a question.
- One sub-agent looks for vulnerabilities. One more for each finding then tries to refute it, and a finding below a confidence of 8 in 10 is dropped.
- A finding has the file, the line, the severity, the category, how it is exploited and how it is mended. Only high and medium findings are reported. A list names what is no finding, among them denial of service, missing rate limits and faults that were there before.
- Outside a git repository the Model is told to say so, and no diff is read.

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- `the inline shell step of a skill or command` (from 17)
- The command table with its built-in prompt commands (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then the requests, the records and the rows are recorded for `-p "/security-review"` and for the shell, in a repository with a remote whose branch adds a file, in one without a remote, in one without a change and outside a repository, and with `disableBundledSkills` `true`. The command starts git through a shell, so the cases run outside the harness's sandbox, as that file says. The body is kept as its length and the names that it holds. Verify: the new fixture tests/fixtures/extensions/security-review-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a branch with changes, then the request carries the four outputs of git at their recorded places, and the facts of the Why in Ryuzi's words (ADR 0025, ADR 0079), with the list of what is no finding. Verify: a test at AS1 reads the request.
- [ ] AC3 Given no git repository, no remote or no change, then the request or the answer is the recorded one, and git's error text does not stand in for a diff. Verify: a test at AS1 for each.
- [ ] AC4 Given the command in the menu, in `system/init` and in the Skill listing, then it is there as recorded, and `disableBundledSkills` keeps it for a person and hides it from the Model. Verify: a test at AS1 and one at AS2.
- [ ] AC5 Given the command's allowed tools, then the read-only git commands of the recording run without a question, and a write or any other command goes through the permission rules. Verify: a test at AS1 with a scripted call of each kind.
- [ ] AC6 `/security-review` was tried on a real Model on one task: a commit that builds a shell command from a request parameter, beside one that only renames a function. The report names the first and not the second. Verify: manual: the pull request names the Model and holds the report. The run needs the owner's yes.
- [ ] AC7 The ledger row of R42 cites the new fixture and tests and loses `/security-review` from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs in a repository on disk, observed through the requests. AS2 on conhost for the menu.

## Edge cases to pin

- A diff that is larger than one command output may be: the body holds the cut that the recording shows, and says that it was cut.
- The text of a commit message is data. The body says so.

## Scope

Owns: skills/security-review.
Touches shared: the command table (one prompt command), and the table of f01-cli-and-print/28 that says how print mode answers a built-in command, when that ticket is done.
Out of scope: `/code-review` (75), and the vendor's hosted scans.

## Open questions

None.
