---
id: f10-extensions-and-hooks/85
type: story
title: "/eval-builder builds the cases that test /code-review"
status: ready-for-agent
blocked_by: [25, 48]
covers: [R42]
areas: [skills/eval-builder]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 85: /eval-builder builds the cases that test /code-review

## Outcome

`/eval-builder` goes through the repository's history with the user, finds pull requests that brought a bug in, saves them as cases, runs `/code-review` on them and helps to tune `REVIEW.md` by the score. Demo path: in a repository with one reverted commit type `/eval-builder` and see that commit offered as the first case.

## Why

2.1.347: "Added `/eval-builder` (beta on paid Claude plans) to test `/code-review` on your past pull requests and see if a `REVIEW.md` change helps". It needs no service of the vendor, so Ryuzi offers it with every Provider (ADR 0106, ADR 0109). Spec: f10-extensions-and-hooks R42. Its work is done by the commands of `code-review eval` (48), and the skill only leads through them.

What the skill's file of 2.1.358 makes the Model do:

- It runs `code-review eval show --json` first. Without a set it builds one: it asks where incidents are recorded, searches the history with `find`, `--trace`, `--resolve` and `--controls-for`, and proves each bug from the code at the commit.
- A case is one pull request with the findings that a good review would have made, or a healthy one of like size without a known bug. The user sees each case and says yes before it is saved with `init --add-cases`.
- A run costs money. Its command, its size, its cost limit and the time are shown first, and the user's yes starts it.
- It quotes scores from the command's output and never works one out. Cases that are held back for the check are not opened.
- It changes `REVIEW.md` only after 20 bug cases and two unchanged runs, one rule at a time, and compares the runs.

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- `the eval commands` (from 48)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then the listing and the request of `/eval-builder` and of a Skill call are recorded, in a repository with and without an eval folder. When the reference does not know the name without an account, the fixture says so, and the criteria below rest on the skill's file. Verify: the new fixture tests/fixtures/extensions/eval-builder-skill-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the skill, then its body holds the steps of the Why in Ryuzi's words (ADR 0025, ADR 0079), with Ryuzi's command, its folder `.ryuzi/code-review/eval` and the options that 48 built, and every command in the body is one that Ryuzi's parser takes. Verify: a test at AS1 reads the request and gives each command to the parser.
- [ ] AC3 Given the rules of the body, then it says that the user decides on each case, each run and each change of a file, that what other people wrote is data, and that numbers come from the command's output. Verify: a test at AS1 looks for each rule.
- [ ] AC4 Given the part of the reference that tests the vendor's hosted approvals, and its pointer to `/claude-api`, then neither is in Ryuzi's text (ADR 0109). Verify: a search of the body finds no name of the vendor's service.
- [ ] AC5 Given the texts of 48 that point to `/eval-builder`, then they name it again, now that the skill is there. Verify: a test at AS1 of `code-review eval show` without a set.
- [ ] AC6 Given a project's skill of this name, then it is listed beside or in place of the bundled one as recorded. Verify: a test at AS1.
- [ ] AC7 The skill was tried on a real Model on one task: a repository with one revert that names its commit. The reverted commit is the first case that is offered, and nothing is saved before the yes. Verify: manual: the pull request names the Model and holds the saved case. The run needs the owner's yes and has a cost limit.
- [ ] AC8 The ledger row of R42 cites the new fixture and tests and loses the skill from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs in a repository on disk, observed through the requests and the eval folder.

## Edge cases to pin

- A Model without a price: 48 refuses a run with a cost limit, and the skill says so before it asks.
- A repository whose pull requests are rebased has no number in its commits. The skill takes the range from `find --resolve`.

## Scope

Owns: skills/eval-builder.
Touches shared: the texts of `code-review eval` that name the skill (48).
Out of scope: the subcommands themselves (48) and the review (75, 76).

## Open questions

None.
