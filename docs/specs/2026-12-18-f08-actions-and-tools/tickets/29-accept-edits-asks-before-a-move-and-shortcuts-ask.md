---
id: f08-actions-and-tools/29
type: story
title: "Accept edits asks before a move, and shortcuts and system files ask first"
status: ready-for-agent
blocked_by: []
covers: [R29, R58]
areas: [permission/moves-and-shortcuts]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Accept edits asks before a move, and shortcuts and system files ask first

## Outcome

In acceptEdits a `mv` asks, and a run that nobody watches needs a rule such as `Bash(mv *)`. On Windows a Bash command that writes, moves or deletes a shortcut or a system file asks. Demo path: in a print run with `--permission-mode acceptEdits`, call `mv a.txt b.txt` with and without the rule.

## Why

Ryuzi runs `mv` in acceptEdits as one of its file commands, as 2.1.337 does, and knows no shortcut or system file. Spec: f08-actions-and-tools R29, R58.

- 2.1.340: accept edits mode asks before every `mv`, and headless, background and scheduled runs in that mode need an allow rule such as `Bash(mv *)`.
- 2.1.341, Windows: Bash commands ask before they write, move or delete shortcuts (`.lnk`) and system files. The strings of 2.1.358 give the reason: "Git Bash can follow a .lnk, desktop.ini, Thumbs.db or very long name here as a link", so the command may act on another place than it names.

[ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) keeps the modes as the reference has them, so the change of acceptEdits needs no amendment.

## Interfaces

Consumes (exists at this ticket's base):
- The file commands that acceptEdits allows inside the working directories (`file_command` in `crates/ryuzi-engine/src/domain/permission/operands.rs`, existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/moves-and-shortcuts-print.json. In acceptEdits: `mv a.txt b.txt`, `mv` with an option, `mv` into a folder, a `mv` joined with another command, `git mv`, `cp`, `rm` and `mkdir`, with no rule and with `Bash(mv *)`. In the default mode with allow rules, in acceptEdits and in bypassPermissions: a redirection, `cp`, `mv` and `rm` on `b.lnk`, on `desktop.ini`, on `Thumbs.db` and on a name longer than the reference takes, and a Write of `b.lnk`. Each case records whether the command ran, the result text and the files. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 The prompt for a `mv` in acceptEdits and for a command on `b.lnk` is recorded at 120x40 in tests/fixtures/authorization/moves-and-shortcuts-120x40.json, with its choices and what each saves. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC3 Given acceptEdits, then each `mv` of AC1 asks, or is refused in print mode, and runs with the rule, as recorded, while `cp`, `rm` and `mkdir` are decided as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given a background Session and a scheduled prompt in acceptEdits, when the Model calls `mv`, then the command does not run without a rule or a person's answer. Verify: a test starts each and reads the files.
- [ ] AC5 Given Windows, then each command on a shortcut, a system file or an overlong name asks as recorded, and the prompt equals the fixture of AC2. Verify: a test at each seam.
- [ ] AC6 The ledger row of R58 has the state `delivered` with the new tests as proof and no gap, and the row of R29 cites the new tests and no longer names `mv` in its gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out.

## Scope

Owns: permission/moves-and-shortcuts.
Touches shared: the Bash decision of the permission domain, which 26, 27 and 28 also change.
Out of scope: protected files (28), dangerous removals (27), the setting that denies in place of asking (15), and the clamp of a workflow's agents (f12-background-and-delegated-work R66).

## Open questions

None.
