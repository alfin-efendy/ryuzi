---
id: f08-actions-and-tools/20
type: story
title: "/sandbox and the sandbox subcommands act as recorded"
status: ready-for-agent
blocked_by: [19]
covers: [R47, R48]
areas: [sandbox/commands]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: /sandbox and the sandbox subcommands act as recorded

## Outcome

`/sandbox` shows the sandbox posture and changes it, and the `sandbox` subcommands install, report and remove the Windows sandbox user and network filters. Demo path: run `/sandbox` and each subcommand and compare the output with the recordings.

## Why

Ryuzi keeps `/sandbox` hidden and has no sandbox to show, and nothing records the subcommands. Spec: f08-actions-and-tools R47, R48.

## Interfaces

Consumes (exists at this ticket's base):
- `Bash and PowerShell commands run sandboxed under the sandbox settings` (from 19)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/sandbox` and the `sandbox` subcommands is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the sandbox on and off, when `/sandbox` runs, then the posture it shows and the change it makes equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 Given each `sandbox` subcommand, then its output and exit status equal the recordings, with the effects on the Windows sandbox user and network filters observed in an isolated profile. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger rows of R47, R48 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out.

## Scope

Owns: sandbox/commands.
Touches shared: the command registry (one entry).
Out of scope: running commands sandboxed (19).

## Open questions

None.
