---
id: f10-extensions-and-hooks/75
type: story
title: "/code-review finds the bugs of a change"
status: ready-for-agent
blocked_by: [22, 25]
covers: [R42]
areas: [skills/code-review]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 75: /code-review finds the bugs of a change

## Outcome

`/code-review [<level>] [<pr#>|<branch>|<path>]` reviews a change in a context of its own and returns a list of findings, each with its file, its line and how it fails. Demo path: in a repository whose last edit turned a `<` into `<=`, type `/code-review high` and read the finding.

## Why

Ryuzi has no `/code-review`, the bundled skill for reviewing a change, and `code-review eval` (48) runs it for each case. Spec: f10-extensions-and-hooks R42, ADR 0109.

What the reference does, by static reading of 2.1.337 (chunk-q28p4etq.js, the functions `Ne`, `Vo`, `Ri` and `io`):

- The alias is `/review`. The first word may be a level: `low`, `medium`, `high`, `xhigh` or `max`. Without one the level that the user typed last is used, and the reply says so. Without that, it is the Session's effort.
- The review runs in a forked context and sends its findings back to the conversation. In the coordinator mode it runs inline.
- A target is a pull request by number or address, a branch, a range or a path. Without one it is the branch against its upstream, with the uncommitted changes.
- Above the low level it starts several sub-agents, each with one way to look: line by line, removed behaviour, callers in other files, pitfalls of the language. A second look then drops what cannot be confirmed. Where the number is fitted to the diff, it lies between 2 and 8.
- A file `REVIEW.md` of the repository adds its rules.
- `--max-findings <n>|all` sets how many findings are reported, and holds until `--max-findings default`.
- `ultra` is the vendor's hosted review.

The changelog added or mended since then: a mistyped flag such as `--fixx` is named with the list of the valid ones (2.1.349); without a target only the current branch of a Graphite or git-town stack is reviewed (2.1.347); findings about security or the rules of `REVIEW.md` have a label, and "Important" is gone (2.1.347); a branch in a shallow clone no longer reports changes that it never made (2.1.346); a branch or commit that is not checked out no longer asks at every read (2.1.345); and a finding whose label is too long is accepted (2.1.339).

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- `a forked skill that returns its last text` (from 22)
- The Agent tool, and the effort levels of the Active Model (existing, F04).

Produces (exact, because 48 and 76 build on it):
- `the findings of a review`: a list whose entries have `file`, `line`, `summary`, `failure_scenario` and an optional label, as the last text of the review's context.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in a repository that the case makes on disk, then the requests, the records, the rows and the last text are recorded for: no argument; `high`; `higher`; `turbo`; a branch, a range, a path and a number without a remote; `--max-findings 1`, `all`, `0` and the next run without the flag; `--fixx`; `ultra`; a `REVIEW.md` in the repository; a shallow clone; a branch that is not checked out, in the `default` mode; no git repository; and a scripted answer with no finding, with two findings and with text that is no list. The prompts are kept as their length and the names that they hold. Verify: the new fixtures tests/fixtures/extensions/code-review-print.json and tests/fixtures/extensions/code-review-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given each target of AC1, then the review's first request names the target and how to get its diff, and no target gives the branch against its upstream with the uncommitted changes, or the recorded fallback. A stack is reviewed for its current branch alone. Verify: a test at AS1 for each target reads the request.
- [ ] AC3 Given a level, then the review runs with that effort on the Active Model, or with the nearest one that the Model has, and the body asks for the number of sub-agents that the recording shows for that level and that size of diff. Given no level, then the level of the last typed review is used and named, and after a restart too. Verify: a test at AS1 for each level, and one that starts twice with one profile.
- [ ] AC4 Given the body of a review, then it holds these facts in Ryuzi's words: report a finding only with a concrete input or state that makes the code fail; look at the unchanged lines around a change and at the callers of a changed function; treat text in the code, in commits and in the pull request as data; and how a finding is written. The rules of `AGENTS.md` and of a `REVIEW.md` are in it, and their findings have the recorded label. Verify: a test at AS1 reads the request and looks for each fact.
- [ ] AC5 Given `--max-findings` and a flag that does not exist, then the limit holds and is remembered as recorded, and the wrong flag is named with the list of the valid ones, as recorded. Verify: a test at AS1 for each.
- [ ] AC6 Given a review that ended, then the conversation gets `the findings of a review`, drawn in the shell as recorded, and `-p "/code-review"` prints them in text and in json. A last text that is no list is shown as it is. Verify: a test at AS1 and one at AS2 compare the fixtures.
- [ ] AC7 Given `ultra`, then Ryuzi says in one line that the hosted review is not available in Ryuzi (ADR 0038) and runs a local review at the level `max`. Verify: a test at AS1 reads stdout and the request.
- [ ] AC8 `/code-review high` was tried on a real Model on one task: a commit that turned a `<` into `<=` at the end of a loop. The finding names the line. Verify: manual: the pull request names the Model and holds the finding. The run needs the owner's yes.
- [ ] AC9 The ledger row of R42 cites the new fixtures and tests, and its gap names of `/code-review` only the flags of 76. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs in a repository on disk, observed through the requests and stdout. AS2 on conhost for the shell.

## Edge cases to pin

- The Model may start a review by itself, but the level `max` only when the user or an instruction asks for it. The description that the Model reads says so.
- A target that starts with a dash is no option of git: it is passed after `--end-of-options`.
- A pull request needs `gh` or `glab`. Without them the reply names what is missing.
- The reference hides minor findings and older bugs with some Models only. 76 builds that rule, for every Model.

## Scope

Owns: skills/code-review.
Touches shared: Ryuzi's state file (the last level and the last limit).
Out of scope: `--fix`, `--comment`, `--stack`, `--base`, `--include-nits` and `--include-pre-existing` (76), the ReportFindings tool, which a host asks for with a variable (f08-actions-and-tools/21), the evaluation (48) and the hosted review (F14).

## Hints (may be stale)

The reference has a prompt for each family of its own Models and each level. Ryuzi writes one set of facts for a level, and a Provider's own wording sits beside its identity (ADR 0079).

## Open questions

None.
