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

With `CLAUDE_CODE_USE_POWERSHELL_TOOL` the PowerShell tool runs a PowerShell command with Bash's inputs, asks with its "PowerShell command" prompt and follows the PowerShell variables. Demo path: run a PowerShell call with the variable set, in print and in the shell, and compare the result and the prompt with the recordings.

## Why

Nothing records the PowerShell tool, and Ryuzi has none. Spec: f08-actions-and-tools R10.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 19 builds on it):
- `the PowerShell tool, offered under CLAUDE_CODE_USE_POWERSHELL_TOOL`

## Acceptance criteria

- [ ] AC1 The reference's PowerShell tool, its gate, its prompt and its variables are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the variable is unset, then the PowerShell tool is not offered, and a call to it gets "No such tool available". Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given the variable is set and a PowerShell command, when the print run decides it, then the result texts and the schema equal the recording. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 Given the variable is set and a command that needs approval, then the "PowerShell command" prompt equals the recording and the call runs, is refused or saves a rule as chosen. Verify: a test at the shell seam compares the fixture.
- [ ] AC5 The ledger row of R10 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out.

## Scope

Owns: tools/powershell.
Touches shared: the tool registry (one entry).
Out of scope: sandboxing of the tool (19).

## Open questions

None.
