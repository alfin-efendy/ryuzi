---
id: f08-actions-and-tools/03
type: story
title: "The Bash shell and the removal prompt follow their variables"
status: ready-for-agent
blocked_by: []
covers: [R5, R7]
areas: [bash/shell-variables]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The Bash shell and the removal prompt follow their variables

## Outcome

The shell the Bash tool starts follows the shell, prefix, Git Bash, environment file and launcher variables and `disableWindowsBashCommandSplit`, and removal and move commands aimed at the workspace are decided with the removal-prompt variables applied. Demo path: set each variable in a print run and compare the command that ran and the decision with the recording.

## Why

Ryuzi reads none of these variables and nothing records their effect. Spec: f08-actions-and-tools R5, R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Bash shell variables, `disableWindowsBashCommandSplit` and removal-prompt variables is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `CLAUDE_CODE_SHELL`, `CLAUDE_CODE_SHELL_PREFIX`, `CLAUDE_CODE_GIT_BASH_PATH`, `CLAUDE_ENV_FILE` or the working-directory and launcher variables, when a Bash command runs, then the shell, the prefix and the environment equal the recording. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given `disableWindowsBashCommandSplit`, then a compound command is split or not as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given a removal or move command aimed at the workspace, its parent or its siblings and the removal-prompt variables, then the decision equals the recording. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 The ledger rows of R5, R7 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: bash/shell-variables.
Touches shared: none.
Out of scope: timeouts and output limits (02), and the PowerShell variables (11).

## Open questions

None.
