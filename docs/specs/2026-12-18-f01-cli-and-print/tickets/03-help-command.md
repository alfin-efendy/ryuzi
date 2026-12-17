---
id: f01-cli-and-print/03
type: story
title: "The help command prints the help of a command"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [cli/help-command]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The help command prints the help of a command

## Outcome

`ryuzi help [command]` prints the help the reference prints for it. Demo path: run `ryuzi help` and `ryuzi help mcp` and compare each with its recording.

## Why

Nothing records whether the root offers `help [command]`, and Ryuzi has no `help` subcommand. Spec: f01-cli-and-print R3.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `help`, `help <command>` for a command that exists and `help <command>` for one that does not is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording of `help` with no operand, when `ryuzi help` runs, then stdout, stderr and the exit status equal it after the substitutions of ADR 0001 and ADR 0003. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the recordings of `help <command>`, when `ryuzi help <command>` runs for each, then stdout, stderr and the exit status equal them. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger row of R3 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: cli/help-command.
Touches shared: the root parser (one command entry).
Out of scope: the `Commands:` rows of the root help, which stay as ADR 0060 sets them.

## Hints (may be stale)

The reference registers it as `new ekt("help").argument("[command]")` in chunk-ht86dyvc.js.

## Open questions

None.
