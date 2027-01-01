---
id: f09-settings-and-policy/34
type: story
title: "The trust dialog names the folder or repository and gives one warning"
status: ready-for-agent
blocked_by: []
covers: [R33, R34]
areas: [trust/dialog]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The trust dialog names the folder or repository and gives one warning

## Outcome

The trust dialog at the start shows the folder or the repository that is being trusted, one warning and the answers, and no list of hooks, rules and settings files. Demo path: start the shell in an untrusted repository whose settings hold a hook and an allow rule, and compare the dialog with the recording.

## Why

2.1.353 changed the dialog "to show only the folder or repository being trusted, one warning and a docs link, in place of lists of its rules, hooks and settings files". The strings of 2.1.358 hold "Trust this repository?", "Trust this repository and your home folder?" and "Files here can run code without asking." Ryuzi draws the dialog of 2.1.337. Spec: f09-settings-and-policy R33, R34.

[ADR 0023](../../../adr/0023-security-guide-without-a-link.md), as amended 2027-01-01, keeps the words of the documentation row without a link.

A folder that was trusted from a start in `d:\w` is asked about again in `D:\w`, because the key of the record keeps the letter as it is. 2.1.341 mended that between the terminal and the editor. f11-peer-and-control-protocols/04 changes the key for the tool servers' records and for trust in one place, so this ticket adds only the test for the dialog.

## Interfaces

Consumes (exists at this ticket's base):
- The trust dialog, the records it writes and what it covers (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/terminal/trust-dialog-120x40.json and at 80x24: a plain folder; a repository's top folder and a folder inside it; the home folder, and a repository that holds it; a folder with hooks, allow rules, added directories and a `.mcp.json`; and a path that wraps. Each answer and Escape is taken once, and the case records the grid, the exit status and the state file. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each folder of AC1, then the dialog's rows equal the recording, with Ryuzi's name, no link and no list. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given each answer, then the state file, the exit status and the last screen equal the recording. Before the answer no request is sent, and no hook and no tool server starts. Verify: a test at the shell seam.
- [ ] AC4 The fixtures of the older dialog, `tests/fixtures/terminal/trust-decline.json`, `tests/fixtures/terminal/trust-two-workspaces.json`, `tests/fixtures/terminal/trust-child-folder.json`, `tests/fixtures/terminal/trust-git-subfolder-and-home.json` and `tests/fixtures/terminal/dialog-wide-trust-120x40.json`, keep their part about what trust covers. A test that compares their dialog rows moves to the new fixture, and the pull request names it. Verify: the suite is green.
- [ ] AC5 Given a folder trusted from `D:\w`, when the shell starts in `d:\w`, then no question is asked. Verify: a test at the shell seam with each spelling.
- [ ] AC6 The ledger rows of R33 and R34 have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: trust/dialog.
Touches shared: the onboarding screens, which stand before the dialog.
Out of scope: trust for a background Session (f12-background-and-delegated-work R39), project files that link to a network share (F10 and F11), and the texts of print mode's notices (R36).

## Open questions

None.
