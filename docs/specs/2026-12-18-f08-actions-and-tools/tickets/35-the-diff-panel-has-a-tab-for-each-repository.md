---
id: f08-actions-and-tools/35
type: story
title: "The /diff panel has a tab for each repository of the Session"
status: ready-for-agent
blocked_by: []
covers: [R44]
areas: [diffs/repositories]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: The /diff panel has a tab for each repository of the Session

## Outcome

`/diff` shows one tab for each repository of the Session, such as one added with `/add-dir`, and it opens in a folder that holds several repositories. The fullscreen sidebar goes on to the changes against the main branch. Demo path: start in a folder with two repositories, change a file in each, and run `/diff`.

## Why

Ryuzi's panel shows one repository and does not open in a folder that is none. Spec: f08-actions-and-tools R44.

- 2.1.352: "Added tabs to `/diff` for your session's repositories, such as one added with `/add-dir`, and `/diff` support for sessions started in a folder that holds several repositories".
- 2.1.353: long repository names are no longer cut in the tabs so that they look the same.
- 2.1.337 already has a third step of the sidebar, the changes against the main branch. The ledger row of R44 names it, and no ticket builds it.

## Interfaces

Consumes (exists at this ticket's base):
- The panel with its files, Turns and lines, and the sidebar that goes from this Session's changes to the uncommitted ones (existing).
- The working directories of the Session, and the reading of a repository's changes (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/terminal/diff-repositories-120x40.json, in the classic and in the fullscreen renderer: one repository; two, the second added with `/add-dir`; a folder that is no repository and holds three; two repositories whose names agree in their first 40 characters; and a branch with a commit that the main branch lacks, with the sidebar taken through its steps. Each case records the grid after each key and the counts of each tab. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given two or more repositories, then `/diff` draws the recorded tabs, each with its own files, counts and lines, and the recorded keys go from one to the next. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given one repository, then the panel is drawn as the recording shows, and the tests of `tests/fixtures/terminal/diff-panel-120x40.json` stay green where 2.1.358 did not change the frame. Verify: a test at the shell seam.
- [ ] AC4 Given a folder that holds several repositories and is none, then the panel opens with their tabs. Given a folder without any, then the answer is the recorded one. Verify: a test at the shell seam.
- [ ] AC5 Given repository names longer than a tab, then two tabs never show the same text. Verify: a test at the shell seam compares the fixture.
- [ ] AC6 Given the fullscreen sidebar on a branch, then its step shows the changes against the main branch as recorded, and the step is left out where the recording leaves it out. Verify: a test at the shell seam.
- [ ] AC7 Given a `Read` deny rule for a file of the second repository, then the panel only counts the file, as it does for the first. Verify: a test at the shell seam.
- [ ] AC8 The ledger row of R44 cites the new fixture and tests, and its gap keeps only `CLAUDE_CODE_DIFF_COPY_ROOT` (ADR 0076). `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the requests and the Session journal out, against the mock Provider. The repositories are made by the test with git on the path and no network.

## Edge cases to pin

- A linked worktree and a submodule beside their main repository.
- A file that the Model created counts its own lines and no blank one after them; 2.1.353 mended that in the reference, and `Edited::created` in `crates/ryuzi-engine/src/domain/working_diff.rs` counts so already.

## Scope

Owns: diffs/repositories.
Touches shared: the diff panel and the sidebar (f02-terminal-interaction R74).
Out of scope: the diff that a Bash command shows (R6, delivered).

## Open questions

None.
