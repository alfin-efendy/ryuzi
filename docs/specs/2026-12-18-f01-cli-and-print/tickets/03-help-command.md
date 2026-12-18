---
id: f01-cli-and-print/03
type: story
title: "The help command prints the help of a command"
status: draft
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
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `help`, `help <command>` for a command that exists (`mcp`) and `help <command>` for one that does not (`nosuchcommand`) is recorded as a fixture under `tests/fixtures/cli/`, from the reference build 2.1.337, run only through the stock measuring harness (print mode on loopback; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording of `help` with no operand, when `ryuzi help` runs, then stdout equals what `ryuzi --help` prints, which is the recorded root help after the substitutions of ADR 0001 and ADR 0003 and the two `Commands:` rows that ADR 0060 adds. Stderr is empty and the exit status is as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the recordings of `help <command>`, when `ryuzi help <command>` runs for each, then stdout, stderr and the exit status equal them. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger row of R3 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: cli/help-command.
Touches shared: the root parser (one command entry).
Out of scope: the `Commands:` rows of the root help, which stay as ADR 0060 sets them.

## Hints (may be stale)

The reference registers it as `new ekt("help").argument("[command]")` in chunk-ht86dyvc.js. That is the parser library's own help command, which prints what `<command> --help` prints.

## Open questions

- Where does the text of `help <command>` come from? `help mcp` prints the help of the `mcp` command, and Ryuzi prints no help for any subcommand today (no fixture records one, and no family spec lists a subcommand's `--help` text). AC3 and the demo path wait for the answer. Recommended: this ticket builds `help` with no operand, `help help` and `help <unknown>`, and `help <command>` prints whatever `<command> --help` prints, the text of each command's help being delivered by the family of that command.
