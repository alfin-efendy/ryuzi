---
id: f08-actions-and-tools/03
type: story
title: "The Bash shell follows its variables"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [bash/shell-variables]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The Bash shell follows its variables

## Outcome

The shell the Bash tool starts follows the shell, prefix, Git Bash, environment file, environment and working-directory variables. Demo path: set each variable in a print run, run a Bash command that prints its environment and its shell, and compare the command that ran with the recording.

## Why

Ryuzi reads only two of these variables so far: `RYUZI_GIT_BASH_PATH` (to find Git Bash, in `crates/ryuzi-engine/src/adapters/output/tools.rs`) and `RYUZI_ENV_FILE` (which it sets for a SessionStart hook, in `crates/ryuzi-engine/src/adapters/output/hooks.rs`). Nothing records the effect of the others. Spec: f08-actions-and-tools R5.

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

`AI_AGENT` keeps its name and gets Ryuzi's in its value ([ADR 0050](../../../adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md), amended 2027-01-01). The reference sets it for itself at start, so that every program it starts has it (`chunk-fjhhx5g5.js`, `RCs`): `claude-code_2-1-337_harness`, unless another product's value is there. A command of the Model always gets `claude-code_2-1-337_agent` (`chunk-wq7wszhr.js`, `x5e`).

The other items of R5 in the surface list: `CLAUDE_CODE_GIT_CHECK_ONLY_IN_REPOSITORY` and `CLAUDE_CODE_SCRIPT_CAPS` do not appear to act on the Bash tool in the comparator's source (a built-in Stop hook and a script runner). AC1 records whether a Bash call shows any effect of them. `CLAUDE_CODE_DISABLE_SHELL_HEAD_START` is the PowerShell tool's (2.1.346 says that it turns off the early start of PowerShell commands), and 11 builds it.

`disableWindowsBashCommandSplit` is read only from managed (policy) settings, only on Windows and only for a command longer than about 8000 bytes (`chunk-19h2agpx.js`). [ADR 0078](../../../adr/0078-measure-managed-settings-in-a-disposable-container.md) leaves the Windows managed-settings folder on static reading until a disposable Windows machine exists, so the harness cannot record it.

## Interfaces

Consumes (exists at this ticket's base):
- `find_bash` and its reading of `RYUZI_GIT_BASH_PATH` in `crates/ryuzi-engine/src/adapters/output/tools.rs` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: a Bash call that prints the shell's name and the named variables, once for each variable of the table with a value that changes the shell, the prefix, the environment or the working directory, and once without any. For `CLAUDE_CODE_GIT_CHECK_ONLY_IN_REPOSITORY` and `CLAUDE_CODE_SCRIPT_CAPS` the fixture states whether the call shows any effect. A Bash command cannot run inside the harness sandbox (`TASK-HEADER.md`, the section on cases in which the comparator starts a shell), so the pull request names the run made outside it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `RYUZI_SHELL`, `RYUZI_SHELL_PREFIX` or `RYUZI_GIT_BASH_PATH`, when a Bash command runs, then the shell that ran it and the prefix the command line carries equal the recording. Given the `CLAUDE_` name of each and the `RYUZI_` name unset, then nothing changes. Verify: a test at the print seam compares the fixtures for the shell and the prefix, not for the whole environment, and a unit test covers the `CLAUDE_` names.
- [ ] AC3 Given `RYUZI_ENV_FILE`, `RYUZI_DONT_INHERIT_ENV`, `RYUZI_SUBPROCESS_ENV_SCRUB`, `RYUZI_SESSION_ID`, `RYUZI_BASH_MAINTAIN_PROJECT_WORKING_DIR`, `RYUZI_DISABLE_IN_PROCESS_SHELL_READS` or `RYUZI_DISABLE_WINDOWS_SHELL_LAUNCHER`, when a Bash command runs, then each named variable in the command's environment, its working directory and its launch are as recorded, and `RYUZI=1` is there where the recording has `CLAUDECODE=1`. The test compares these named members only, so a machine-specific value does not matter. Verify: a test at the print seam compares the fixtures, and a unit test covers the `CLAUDE_` names.
- [ ] AC4 Given no `AI_AGENT` in Ryuzi's environment, or one that starts with `ryuzi_`, when Ryuzi starts a hook, a tool server, a `headersHelper` or the status line's command, then that program reads `AI_AGENT=ryuzi_<version>_harness`, with `-` for each `.` of the version. Given `AI_AGENT=other_1`, then these programs read `other_1`. In both cases a Bash command of the Model reads `ryuzi_<version>_agent`. Verify: a test at the print seam for the hook, the server, the helper and Bash in both cases, and one for the status line in the terminal.
- [ ] AC5 The ledger row of R5 has the state `partial`, with the new tests as proof and a gap that names `disableWindowsBashCommandSplit` (static reading only, [ADR 0078](../../../adr/0078-measure-managed-settings-in-a-disposable-container.md)) and each variable that AC1 found to show no effect in a Bash call. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: bash/shell-variables.
Touches shared: the environment that Ryuzi gives to hooks, tool servers, helpers and the status line (`AI_AGENT` only).
Out of scope: timeouts (02), output limits (31), removals and their variables (27), the user's start files (40), and the PowerShell tool (11), whose commands get the `AI_AGENT` of a Bash command.

## Open questions

None.
