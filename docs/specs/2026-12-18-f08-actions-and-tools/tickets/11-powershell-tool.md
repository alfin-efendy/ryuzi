---
id: f08-actions-and-tools/11
type: story
title: "The PowerShell tool runs under its gate"
status: ready-for-agent
blocked_by: []
covers: [R10]
areas: [tools/powershell]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: The PowerShell tool runs under its gate

## Outcome

With `RYUZI_USE_POWERSHELL_TOOL` the PowerShell tool runs a PowerShell command with Bash's inputs, asks with its "PowerShell command" prompt and follows the PowerShell variables. Demo path: run a PowerShell call with the variable set, in print and in the shell, and compare the result and the prompt with the recordings.

## Why

Nothing records the PowerShell tool, and Ryuzi has none. Spec: f08-actions-and-tools R10.

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): each `CLAUDE_CODE_<X>` becomes `RYUZI_<X>`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name. A text that names a variable, such as the comparator's warning "To use PowerShell, set CLAUDE_CODE_USE_POWERSHELL_TOOL=1", names the Ryuzi variable in Ryuzi.

| Comparator's name | Ryuzi's name | What the comparator's source shows |
|---|---|---|
| `CLAUDE_CODE_USE_POWERSHELL_TOOL` | `RYUZI_USE_POWERSHELL_TOOL` | The gate. `1` turns the tool on and `0` turns it off (`chunk-cw4tx8gp.js`, `chunk-h3bma54t.js`). Unset, the tool is off, and the comparator's spinner tip calls it a preview (`chunk-ddj4da5a.js`). |
| `CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY` | `RYUZI_DISABLE_POWERSHELL_CMD_RM_DENY` | Turns off the denial of the `cmd` style removals `rd`, `rmdir`, `del` and `erase` (`chunk-38kgbnz8.js`, function `un`). |
| `CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK` | `RYUZI_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK` | Turns off a safety check on aliases that shadow a command (`chunk-19h2agpx.js`, function `ili`). |
| `CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD` | `RYUZI_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD` | Turns off a guard against a command whose text reads as a type and a library file, like `[name, path]` (`chunk-19h2agpx.js`, function `Hm`). |
| `CLAUDE_CODE_POWERSHELL_RESPECT_EXECUTION_POLICY` | `RYUZI_POWERSHELL_RESPECT_EXECUTION_POLICY` | Without it the shell is started with `-ExecutionPolicy Bypass` (`chunk-19h2agpx.js`, function `YQr`). |
| `CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS` | `RYUZI_PWSH_PARSE_TIMEOUT_MS` | The time the parse of a command may take, 5000 ms by default (`chunk-19h2agpx.js`, function `AH`). |
| `CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP` | `RYUZI_DISABLE_POWERSHELL_PARSER_OVERLAP` | Turns off an overlap of the parse with the first attempt, so it may change timing only. |

The prompt's title is "PowerShell command", and the comparator draws "Run PowerShell command" when its layout fits the prompt to the window and "PowerShell command · unsandboxed" for a command that runs outside the sandbox (`chunk-7efwbsvy.js`, the `isFitted` branch). AC1 records which title appears in which conditions.

Words, by [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md): the tool's name and input keys with their JSON types are the interface, and the tool's description is Ryuzi's own. Short functional result texts are kept.

## Interfaces

Consumes (exists at this ticket's base):
- Bash's inputs, result texts and prompt, which the PowerShell tool shares (`apps/cli/tests/tool_loop.rs`, `apps/cli/tests/terminal_shell.rs`, existing).
- The tool registry and the permission prompt (existing).

Produces (exact, because 19 builds on it):
- `the PowerShell tool, offered under CLAUDE_CODE_USE_POWERSHELL_TOOL`
- The same gate in Ryuzi is `RYUZI_USE_POWERSHELL_TOOL`. Ticket 19 reads the line above as the comparator's name for it.

## Acceptance criteria

- [ ] AC1 The reference's PowerShell tool is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: the tool's offer and input schema with the gate set and unset; a command that runs and prints; a command refused or asked about; the prompt in the shell with its choices and its title in each condition the source names; and one case for each variable of the table, with a value that changes the result. For `CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP` the fixture states whether the variable has any effect. A PowerShell command cannot run inside the harness sandbox (`TASK-HEADER.md`, the section on cases in which the comparator starts a shell), so the pull request names the run made outside it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `RYUZI_USE_POWERSHELL_TOOL` is unset, then the PowerShell tool is not offered, and a call to it gets the error that the recordings show for an absent tool, `<tool_use_error>Error: No such tool available: PowerShell</tool_use_error>`. Given only `CLAUDE_CODE_USE_POWERSHELL_TOOL` is set, then the tool is still not offered. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `RYUZI_USE_POWERSHELL_TOOL` is `1` and a PowerShell command, when the print run decides it, then the result texts equal the recording, and the tool's input keys and their JSON types in the request equal the recording's, with the description left out. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 Given the gate is set and a command that needs approval, then the prompt's title, its command and description and its choices equal the recording, and the call runs, is refused or saves a rule as chosen. Verify: a test at the shell seam compares the fixture.
- [ ] AC5 Given each variable of the table other than the gate, set to the value of its fixture, then the decision on the command, the shell's launch arguments or the parse outcome equals the recording. Verify: a test at the print seam compares the fixtures, and a unit test covers the `CLAUDE_` names.
- [ ] AC6 The ledger row of R10 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, or the state `partial` with a gap that names each variable whose recording shows no effect. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out.

## Scope

Owns: tools/powershell.
Touches shared: the tool registry (one entry).
Out of scope: sandboxing of the tool (19), the warning that denying Bash turns off the PowerShell tool (F09), the spinner tip for the variable (F02), and `CLAUDE_CODE_DISABLE_SHELL_HEAD_START`, which the surface list gives to R5 (03).

## Open questions

None.
