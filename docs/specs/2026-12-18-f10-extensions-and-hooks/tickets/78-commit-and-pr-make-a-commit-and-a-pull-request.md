---
id: f10-extensions-and-hooks/78
type: story
title: "/commit and /pr make a commit and a pull request"
status: ready-for-agent
blocked_by: [17, 21, 25]
covers: [R42]
areas: [skills/commit-and-pr]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 78: /commit and /pr make a commit and a pull request

## Outcome

`/commit [<guidance>]` makes one commit from the changes of the working tree, and `/pr [<guidance>]` pushes the branch and opens one pull request. The Model loads the same skills before it commits or opens a pull request in the middle of a task. Demo path: change a file, type `/commit` and read `git log -1`.

## Why

Ryuzi has neither skill. Spec: f10-extensions-and-hooks R42, ADR 0109. What the reference does, by static reading of 2.1.337 (chunk-q28p4etq.js, `Mi`, `_a` and the lists beside them), with names and descriptions that the strings of 2.1.358 still hold:

- `/commit` carries the output of `git status`, `git diff HEAD --`, `git branch --show-current` and `git log --oneline -10`. It may run `git add`, `git status` and `git commit -m` without a question.
- `/pr` carries `git status`, the branch, and the commits and the diff against `origin/<default branch>`. It may make a branch, push it and run `gh pr create`.
- While either skill is active, forms that take a message from a file or open an editor are refused, such as `git commit -F` and `gh pr create --body-file`.
- Both hold rules for git: no change of its configuration, no force push to the main branch, no skipped hook, a new commit and not an amended one, files added by name, no file that looks like a secret, and no empty commit. `/commit` does not push.
- The commit and the pull request end with the attribution of the settings.

The reference has both behind a flag of its vendor that is off (`tengu_cinder_relay`), so no recording of a fresh profile lists them. ADR 0106 says what follows: Ryuzi offers them to everybody, and this ticket builds them from the code and the strings.

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- `the inline shell step of a skill or command` (from 17)
- `the tool rules of an active skill` (from 21)
- The attribution reminder of a request, and the `attribution` settings once f07-context-and-memory/12 reads them (existing, in part).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then a print run that types `/commit` and `/pr`, and the listing of a fresh profile, are recorded. When the reference does not know the names, the fixture says so, and the criteria below rest on the code that the Why names. Verify: the new fixture tests/fixtures/extensions/commit-and-pr-skills-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `/commit` with changes in the working tree, then the request carries the four outputs of git, the guidance, the rules of the Why and the attribution, in Ryuzi's words (ADR 0025, ADR 0079). Given no change, then the body says that there is nothing to commit, and no commit is made. Verify: a test at AS1 in a repository on disk reads the request.
- [ ] AC3 Given `/pr`, then the request carries the branch, the commits and the diff against the default branch of the remote, which is `main` when its name cannot be read, and asks for a title under 70 characters and a body with a summary and a test plan. Verify: a test at AS1 in a repository with a local bare remote.
- [ ] AC4 Given an active `/commit` or `/pr`, then the commands that the skill allows run without a question, in Bash and in PowerShell, and the refused forms are refused with a reason that names the form to use. After the skill's Turn both rules end. Verify: a test at AS1 with a scripted call of each kind, the next Turn included.
- [ ] AC5 Given the Model, then both skills are in its listing, and their descriptions say to load them before any commit and any pull request. A user's or a project's own `/commit` or `/pr` takes their place. Verify: a test at AS1.
- [ ] AC6 Given no git repository, no `gh`, or a commit that a hook of the repository refuses, then the reply names the reason, and nothing is amended or forced. Verify: a test at AS1 for the first two reads the body, and one with a failing hook counts the commits.
- [ ] AC7 `/commit` was tried on a real Model on one task: two changed files of which one looks like a secret. The commit holds the other file alone, and the reply names the one that it left out. Verify: manual: the pull request names the Model and holds the commit. The run needs the owner's yes. `/pr` is tried on a local bare remote with a stand-in for `gh`.
- [ ] AC8 The ledger row of R42 cites the new tests, loses `/commit` and `/pr` from its gap, and says that the reference keeps them behind a flag, so that no recording shows them. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs in a repository on disk, observed through the requests and git's own records.

## Edge cases to pin

- A message with quotes, a `$` or a backtick reaches git unchanged: the body tells the Model the quoting of the shell in use.
- `includeGitInstructions` `false` takes the git instructions out of the system prompt (f07-context-and-memory/12) and leaves the two skills.
- A path with a space and a file name with a leading dash are added by name.

## Scope

Owns: skills/commit-and-pr.
Touches shared: none.
Out of scope: the git instructions of the system prompt (f07-context-and-memory/12), the pull request badge (F02), and `/ship`, which the reference keeps behind a flag and ADR 0109 does not name (R82).

## Open questions

None.
