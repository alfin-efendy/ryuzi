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

The shell the Bash tool starts follows the shell, prefix, Git Bash, environment file, environment and working-directory variables, and removal and move commands aimed at the workspace are decided with the removal-prompt variables applied. Demo path: set each variable in a print run, run a Bash command that prints its environment and its shell, and compare the command that ran and the decision with the recording.

## Why

Ryuzi reads only two of these variables so far: `RYUZI_GIT_BASH_PATH` (to find Git Bash, in `crates/ryuzi-engine/src/adapters/output/tools.rs`) and `RYUZI_ENV_FILE` (which it sets for a SessionStart hook, in `crates/ryuzi-engine/src/adapters/output/hooks.rs`). Nothing records the effect of the others. Spec: f08-actions-and-tools R5, R7.

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): every `CLAUDE_CODE_<X>` and `CLAUDE_<X>` below becomes `RYUZI_<X>`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name. `CLAUDECODE` is `RYUZI=1` ([ADR 0046](../../../adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md)).

| Comparator's name | Ryuzi's name |
|---|---|
| `CLAUDE_CODE_SHELL` | `RYUZI_SHELL` |
| `CLAUDE_CODE_SHELL_PREFIX` | `RYUZI_SHELL_PREFIX` |
| `CLAUDE_CODE_GIT_BASH_PATH` | `RYUZI_GIT_BASH_PATH` |
| `CLAUDE_ENV_FILE` | `RYUZI_ENV_FILE` |
| `CLAUDE_CODE_DONT_INHERIT_ENV` | `RYUZI_DONT_INHERIT_ENV` |
| `CLAUDE_CODE_SUBPROCESS_ENV_SCRUB` | `RYUZI_SUBPROCESS_ENV_SCRUB` |
| `CLAUDE_CODE_SESSION_ID` | `RYUZI_SESSION_ID` |
| `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR` | `RYUZI_BASH_MAINTAIN_PROJECT_WORKING_DIR` |
| `CLAUDE_CODE_DISABLE_IN_PROCESS_SHELL_READS` | `RYUZI_DISABLE_IN_PROCESS_SHELL_READS` |
| `CLAUDE_CODE_DISABLE_WINDOWS_SHELL_LAUNCHER` | `RYUZI_DISABLE_WINDOWS_SHELL_LAUNCHER` |
| `CLAUDE_CODE_DISABLE_DANGEROUS_RM_TIMEOUT` | `RYUZI_DISABLE_DANGEROUS_RM_TIMEOUT` |
| `CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT` | `RYUZI_DISABLE_INLINE_SHELL_RM_PROMPT` |
| `CLAUDE_CODE_STRICT_INLINE_SHELL_RM_PROMPT` | `RYUZI_STRICT_INLINE_SHELL_RM_PROMPT` |

The rest of the surface list's R5 items are not decided here. `AI_AGENT` is an open decision, because its value names the product (D59 of the delivery map, noted in [ADR 0050](../../../adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md)), so this ticket does not set it. `CLAUDE_CODE_DISABLE_SHELL_HEAD_START`, `CLAUDE_CODE_GIT_CHECK_ONLY_IN_REPOSITORY` and `CLAUDE_CODE_SCRIPT_CAPS` do not appear to act on the Bash tool in the comparator's source (the PowerShell parser, a built-in Stop hook and a script runner). AC1 records whether a Bash call shows any effect of them.

`disableWindowsBashCommandSplit` is read only from managed (policy) settings, only on Windows and only for a command longer than about 8000 bytes (`chunk-19h2agpx.js`). [ADR 0078](../../../adr/0078-measure-managed-settings-in-a-disposable-container.md) leaves the Windows managed-settings folder on static reading until a disposable Windows machine exists, so the harness cannot record it.

## Interfaces

Consumes (exists at this ticket's base):
- `find_bash` and its reading of `RYUZI_GIT_BASH_PATH` in `crates/ryuzi-engine/src/adapters/output/tools.rs` (existing).
- The refusal of a recursive forced removal of the project root, and the permission records of a refused call ([ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) amendments; existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: a Bash call that prints the shell's name and the named variables, once for each variable of the table with a value that changes the shell, the prefix, the environment or the working directory, and once without any. For `CLAUDE_CODE_DISABLE_SHELL_HEAD_START`, `CLAUDE_CODE_GIT_CHECK_ONLY_IN_REPOSITORY` and `CLAUDE_CODE_SCRIPT_CAPS` the fixture states whether the call shows any effect. For the removal-prompt variables the fixtures cover a removal and a move of the workspace, its parent and a sibling, in print mode and in the shell with an `ask` rule for `rm`, and the dangerous-removal dialog left unanswered for longer than its 120000 ms timeout. A Bash command cannot run inside the harness sandbox (`TASK-HEADER.md`, the section on cases in which the comparator starts a shell), so the pull request names the run made outside it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `RYUZI_SHELL`, `RYUZI_SHELL_PREFIX` or `RYUZI_GIT_BASH_PATH`, when a Bash command runs, then the shell that ran it and the prefix the command line carries equal the recording. Given the `CLAUDE_` name of each and the `RYUZI_` name unset, then nothing changes. Verify: a test at the print seam compares the fixtures for the shell and the prefix, not for the whole environment, and a unit test covers the `CLAUDE_` names.
- [ ] AC3 Given `RYUZI_ENV_FILE`, `RYUZI_DONT_INHERIT_ENV`, `RYUZI_SUBPROCESS_ENV_SCRUB`, `RYUZI_SESSION_ID`, `RYUZI_BASH_MAINTAIN_PROJECT_WORKING_DIR`, `RYUZI_DISABLE_IN_PROCESS_SHELL_READS` or `RYUZI_DISABLE_WINDOWS_SHELL_LAUNCHER`, when a Bash command runs, then each named variable in the command's environment, its working directory and its launch are as recorded, and `RYUZI=1` is there where the recording has `CLAUDECODE=1`. The test compares these named members only, so a machine-specific value does not matter. Verify: a test at the print seam compares the fixtures, and a unit test covers the `CLAUDE_` names.
- [ ] AC4 Given a removal or move command aimed at the workspace, its parent or a sibling, and each removal-prompt variable, then the decision, the dialog and its timeout equal the recording. Verify: a test at the print seam compares the print fixtures, and a test at the shell seam compares the fixtures of the shell.
- [ ] AC5 The ledger row of R7 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R5 has the state `partial`, with the new tests as proof and a gap that names `AI_AGENT` (its value waits for D59), `disableWindowsBashCommandSplit` (static reading only, [ADR 0078](../../../adr/0078-measure-managed-settings-in-a-disposable-container.md)) and each variable that AC1 found to show no effect in a Bash call. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out for the dialog of AC4.

## Scope

Owns: bash/shell-variables.
Touches shared: none.
Out of scope: timeouts and output limits (02), the PowerShell variables (11), the value of `AI_AGENT`, and the permission rules that decide a removal (F09).

## Open questions

None.
