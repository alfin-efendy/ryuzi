---
id: f08-actions-and-tools/19
type: story
title: "Bash and PowerShell commands run sandboxed"
status: draft
blocked_by: [11]
covers: [R46]
areas: [sandbox/run]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: Bash and PowerShell commands run sandboxed

## Outcome

With the `sandbox` settings, Bash and PowerShell commands run sandboxed, `dangerouslyDisableSandbox` asks to run one outside, and the sandbox variables apply. Demo path: run a command that writes outside the allowed paths with the sandbox on and compare the result and the prompt with the recordings.

## Why

Nothing records the sandbox, and Ryuzi has none; Bash's `dangerouslyDisableSandbox` input is not in Ryuzi's schema. Spec: f08-actions-and-tools R46.

## Interfaces

Consumes (exists at this ticket's base):
- `the PowerShell tool, offered under CLAUDE_CODE_USE_POWERSHELL_TOOL` (from 11)
Produces (exact, because 20 builds on it):
- `Bash and PowerShell commands run sandboxed under the sandbox settings`

## Acceptance criteria

- [ ] AC1 The reference's sandbox settings, `dangerouslyDisableSandbox` and the sandbox variables are recorded as fixtures, with the harness of `stock/TASK-HEADER.md`. Every case that starts a shell or an installed sandbox user is listed under the heading "To be run outside the sandbox", and the sandbox install of the reference stays outside the harness (open question 3). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the sandbox settings and a Bash command that writes outside the allowed paths, then the command is refused by the sandbox and the result equals the recording. Verify: a test at the print seam compares the fixture and observes the files.
- [ ] AC3 Given the same for a PowerShell command, then the result equals the recording. Verify: a test at the print seam compares the fixture and observes the files.
- [ ] AC4 Given `dangerouslyDisableSandbox`, then the call asks and runs outside the sandbox only when approved, as recorded, and the Bash schema carries the input. Verify: a test at the shell seam compares the fixture.
- [ ] AC5 The ledger row of R46 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out.

## Scope

Owns: sandbox/run.
Touches shared: the Bash and PowerShell tools.
Out of scope: `/sandbox` and the `sandbox` subcommands (20), and `edit-sandbox-settings` (25).

## Open questions

1. Which mechanism enforces the sandbox on Windows? The reference delegates to its vendor runtime (a sandbox user plus an egress filter), which Ryuzi cannot ship as is. An own mechanism is a deliberate difference and needs an ADR before this ticket is built.
2. What turns the sandbox on? The reference gates the Windows sandbox with a vendor flag or `CLAUDE_CODE_NANKEEN_KESTREL`. Whether Ryuzi turns it on by the `sandbox` settings alone, or by a `RYUZI_` variable (ADR 0004), is a spec decision.
3. How is the reference's sandbox recorded? Its Windows install self-elevates, creates a local user and network filters, and the harness may change nothing outside the probe folder. The owner decides whether the install is made on a machine he accepts changing, or whether AC2 to AC4 are cut down to what the harness can record.
