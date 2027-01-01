---
id: f02-terminal-interaction/171
type: story
title: "The footer shows the pull request of the branch"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [footer/pull-request-badge]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 171: The footer shows the pull request of the branch

## Outcome

In a repository whose branch has an open pull request, the first badge of the footer names it with its state, and a click opens it. Demo path: put a stand-in `gh` on `PATH` that answers for the branch, open the shell and see `PR #12`.

## Why

The ledger of R30 held this back for the owner. The rule is settled by product-parity/D3: Ryuzi does what the reference does. The reference asks the user's own `gh` in the background and shows the badge by default: `prStatusFooterEnabled??!0` in chunk-7efwbsvy.js, `gh pr view --json number,title,state,isDraft,statusCheckRollup,reviewDecision,...` in chunk-19h2agpx.js. `prUrlTemplate` rewrites the address. `/config` turns it off. The risk is medium, because Ryuzi starts a program by itself that uses the user's GitHub sign-in. Spec: f02-terminal-interaction R30.

## Interfaces

Consumes (exists at this ticket's base):
- The footer's badges, the finder of programs on `PATH`, and the git reading of the folder (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in a local repository with a remote on `github.com`, with a stand-in `gh` that writes its arguments, its folder and its environment to a file, when the branch has an open, a draft, a merged and a closed pull request, failing and pending checks, each review state, and none, when `gh` is missing, fails, hangs and answers with a limit, when the branch changes during the Session, with `prUrlTemplate`, with `prStatusFooterEnabled: false`, outside a repository and in a folder that nobody trusted, then the calls with their times, the badge's cells, its link and the `pr` member of the status line are recorded. Verify: the new fixture tests/fixtures/terminal/pull-request-badge-120x40.json exists, names the reference build, and `make docs-check` accepts it. The run makes no connection outside the loopback.
- [ ] AC2 Given each state, then the badge's text, colour and place equal the recording, before the badges of `footerLinksRegexes`. Verify: a test at the terminal seam with the stand-in compares the fixture.
- [ ] AC3 Given the calls, then Ryuzi starts `gh` with the recorded arguments and no more often than recorded, no key waits for it, it gets no credential of Ryuzi, and it ends with the shell. Verify: a test reads the stand-in's file and looks for processes of the run.
- [ ] AC4 Given no `gh`, no repository, an untrusted folder or `prStatusFooterEnabled: false`, then `gh` is not started as recorded and no badge shows. Verify: the same test.
- [ ] AC5 Given `prUrlTemplate`, then the badge links to the filled template, each value encoded, and a template of another scheme than `https` is ignored. Verify: a unit test with the placeholders `{host}`, `{owner}`, `{repo}`, `{number}` and `{url}`.
- [ ] AC6 A title or a name that `gh` returns cannot bring a control character to the terminal. Verify: a test with such an answer.
- [ ] AC7 The ledger rows of R30 and R27 cite the fixture and tests, and the gap of R30 no longer names the owner's decision. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. No test starts a real `gh`.

## Scope

Owns: footer/pull-request-badge.
Touches shared: the status line's input (one member), `.ryuzi.json` (one key).
Out of scope: the row of `/config` (f09-settings-and-policy/24), `--from-pr` (F06), and a review on a hosted service.

## Open questions

None.
