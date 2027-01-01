---
id: f03-command-and-mention-discovery/15
type: story
title: "The @ list offers a file that was made during the Session"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [discovery/index-refresh]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: The @ list offers a file that was made during the Session

## Outcome

A file that the agent, the user or another program makes, renames or deletes during the Session is offered or gone in the @ list without a restart. Demo path: open the shell, type `@rep` and see no match, make `report.txt` in another window, wait five seconds, type `@rep` again and see the file.

## Why

Ryuzi reads the index once for a folder (`Files::start` in `apps/cli/src/adapters/input/tui/composer/types.rs`), so a new file is never offered until a restart. The reference reads it again when it is used and five seconds have passed or the git index has changed (chunk-bvx2hrjb.js: `var se=5000,oe=1000`, `o!==e.lastGitIndexMtime`). Outside git it keeps a listing that took longer than one second. Spec: f03-command-and-mention-discovery R21.

## Interfaces

Consumes (exists at this ticket's base):
- The index that a worker thread reads, and the list that is made again when it arrives (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in a git repository and outside one, when a file is made, renamed and deleted beside the running shell and `@` with a query is typed 1, 4 and 6 seconds after it, and when `git add` changes the index within the five seconds, then the rows after each step are recorded. Verify: the new fixture tests/fixtures/discovery/mention-index-refresh-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the steps of the fixture, then the rows equal the recording. Verify: a test at the terminal seam compares the steps, and a test with a controlled clock covers 4,999 and 5,000 ms and a changed time of the git index.
- [ ] AC3 Given a folder outside git whose listing took more than one second, then it is not read again. Verify: a test with a controlled clock.
- [ ] AC4 While the index is read again, the list shows the rows of the old one, no key waits, and at most one reading runs. A reading that fails leaves the old index in place, and the next use tries again. Verify: a test with a source that blocks and one that fails.
- [ ] AC5 Given an open list, when a new index arrives that changes its rows, then the selected row stays selected if it is still there. Verify: a test at the adapter seam.
- [ ] AC6 The ledger row of R21 names the tests and loses this part of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- `/clear` while the index of a large repository is read: the list finds files afterwards (2.1.353: "`@` finding no files after running `/clear` while a large repository was being indexed").
- The Session moves to a worktree and back.

## Scope

Owns: discovery/index-refresh.
Touches shared: none.
Out of scope: which files the index holds (10) and the `fileSuggestion` command (13), which runs for every query.

## Open questions

None.
