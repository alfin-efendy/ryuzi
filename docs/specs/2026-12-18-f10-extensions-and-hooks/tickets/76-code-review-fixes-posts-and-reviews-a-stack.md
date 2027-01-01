---
id: f10-extensions-and-hooks/76
type: story
title: "/code-review fixes its findings, posts them and reviews a stack"
status: ready-for-agent
blocked_by: [75]
covers: [R42]
areas: [skills/code-review-flags]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 76: /code-review fixes its findings, posts them and reviews a stack

## Outcome

`/code-review --fix` applies the findings to the working tree, `--comment` posts them on the pull request, and `--stack` reviews a branch together with those it is stacked on. Minor findings and older bugs stay hidden until their flag is given. Demo path: type `/code-review high --fix` on a branch with a seeded bug and read the diff.

## Why

75 builds the review and leaves its flags out. Spec: f10-extensions-and-hooks R42, ADR 0109.

- `--fix`: after the findings are reported, each one is fixed in the working tree. A fix that would change intended behaviour, needs changes far outside the diff or rests on a wrong finding is skipped and named (chunk-q28p4etq.js, `ki`).
- `--comment`: each finding becomes an inline comment of the GitHub pull request, with a tool for it when the Session has one and otherwise with `gh api`. On a GitLab merge request it is one general note through `glab` (`mi` and `fi`). Without a pull request the findings are printed, and the reply says that the flag was ignored.
- `--stack`: reviews "a branch and those it is stacked on in one run, with findings grouped by branch. With `--comment`, each finding goes to its own branch's pull request" (2.1.352).
- `--include-nits` and `--include-pre-existing`: below the level `max`, the review looks for missed bugs, and minor findings and bugs that were there before the change are left out unless the flag is given (2.1.348, 2.1.352). The entries name Opus 5.5 and Fable. In Ryuzi both hold for every Model (ADR 0106).
- `--base <branch>`: the review is of the user's own changes against that branch. 2.1.354 fixed that it "often" reviewed the named branch, and Ryuzi does not copy that fault.

## Interfaces

Consumes (exists at this ticket's base):
- `the findings of a review` (from 75)
- The Bash tool with its permission rules, and `gh` or `glab` where the user has them (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in a repository on disk with stand-ins for `gh` and `glab` on `PATH`, then the requests and the last text are recorded for: `--fix`; `--comment` with a GitHub number, with a GitLab address, with a branch that has no pull request and without `gh`; `--stack` on a branch on top of two others, alone and with `--comment`; `--base main`; each of the two `--include` flags and none, at `high` and at `max`; and `--fix --comment` together. A case that runs a stand-in starts a shell, so it runs outside the harness's sandbox, as that file says. Verify: the new fixture tests/fixtures/extensions/code-review-flags-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `--fix`, then the conversation that gets the findings is asked to fix each one and to name each one that it skipped, with the three reasons of the Why. Verify: a test at AS1 with a scripted finding reads the request, and the file after a scripted Edit.
- [ ] AC3 Given `--comment` and a pull request, then the body asks for one comment for each finding at its file and line, and a suggestion block only where it mends the whole finding. On GitLab it asks for one note with all findings. Given no pull request or no `gh`, then the findings are printed and the reply says why nothing was posted. Verify: a test at AS1 for each case reads the request. The command that posts goes through the permission rules like any other.
- [ ] AC4 Given `--stack`, then every branch from the base up is reviewed against the one below it, the findings are grouped by branch, and with `--comment` each goes to the pull request of its own branch. Verify: a test at AS1 in a repository with three stacked branches reads the request.
- [ ] AC5 Given a level below `max` and no `--include` flag, then minor findings and bugs that were there before the change are not reported. Each flag adds its kind, and `max` reports both. Below `max` the review also looks for bugs that the first look missed, where the recording shows it. Verify: a test at AS1 for each of the four cases reads the requests for both rules.
- [ ] AC6 Given `--base <branch>`, then the diff is that of the checked-out branch against the named one. Verify: a test at AS1 reads the named range.
- [ ] AC7 `--fix` was tried on a real Model on the task of 75. The loop is right after the run, and nothing else changed. Verify: manual: the pull request names the Model and holds the diff. The run needs the owner's yes, and nothing is posted to a real pull request.
- [ ] AC8 The ledger row of R42 cites the new fixture and tests and loses `/code-review` from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs in a repository on disk with stand-ins for `gh` and `glab`, observed through the requests, the stand-ins' logs and the working tree.

## Edge cases to pin

- `--post` and `--no-post` belong to the hosted review. They are answered as the recorded line says, without the vendor's address.
- `--fix` in plan mode: the findings are reported and nothing is changed.
- The recorded argument hint of 2.1.358 is `[--fix] [--comment] [<pr#>|<branch>|<path>] [--stack] [--max-findings <n>|all] [--include-nits] [--include-pre-existing]`. It does not name `--base`.

## Scope

Owns: skills/code-review-flags.
Touches shared: the argument reader of `/code-review` (75).
Out of scope: making a pull request (78), and the hosted review (F14).

## Open questions

None.
