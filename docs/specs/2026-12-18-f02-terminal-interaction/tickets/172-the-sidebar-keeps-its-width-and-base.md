---
id: f02-terminal-interaction/172
type: story
title: "The diff sidebar keeps its width and its base for the next launch"
status: ready-for-agent
blocked_by: []
covers: [R74]
areas: [screen/sidebar-memory]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 172: The diff sidebar keeps its width and its base for the next launch

## Outcome

The width that the user gives the sidebar and the changes that Ctrl+X B chose are there again at the next launch. Demo path: drag the sidebar's border ten cells, press Ctrl+X B, exit, start again in the same repository. Both are as they were.

## Why

The ledger of R74 says that the reference keeps the width for the next launch and the choice for the repository, read from its source only, and that Ryuzi forgets both when the shell exits. Spec: f02-terminal-interaction R74.

## Interfaces

Consumes (exists at this ticket's base):
- The sidebar with its width and base, and `diffSidebarOpen` in the state file (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in a repository with changes before and during the Session, when the border is dragged and the base is changed, then the shell exits and starts again in the same repository, in another one, in a linked worktree and at a narrower screen, then the profile's files and the sidebar at the start are recorded. A commit made by another program while the shell is idle is a further case. Verify: the new fixture tests/fixtures/terminal/diff-sidebar-memory-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each restart, then the width and the base equal the recording, and the keys in Ryuzi's state file have the recorded names. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a kept width that the screen cannot hold, then the sidebar takes the width that the recording shows and the kept one stays for a wider screen. Verify: the same test.
- [ ] AC4 Given two shells that change the width, then the later one wins and neither damages the state file. Verify: a test with two shells.
- [ ] AC5 Given the commit of another program, then the sidebar shows it in the recorded time. Verify: the same test with the recorded limit.
- [ ] AC6 The ledger row of R74 cites the fixture and tests and loses these parts of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/sidebar-memory.
Touches shared: the state file (two keys).
Out of scope: `fileCheckpointingEnabled` (f08-actions-and-tools/18).

## Open questions

None.
