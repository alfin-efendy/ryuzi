---
id: f01-cli-and-print/02
type: story
title: "Parser shapes match their recorded fixtures"
status: ready-for-agent
blocked_by: []
covers: [R4, R8, R9]
areas: [cli/parser-fixtures]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Parser shapes match their recorded fixtures

## Outcome

Every version, short-flag, attached-value, unknown-option and hidden-option shape that the reference recorded is compared with Ryuzi in a test, and Ryuzi matches it. Demo path: run the new test of the parser fixtures and see each recorded invocation pass.

## Why

The rows are pinned as non-successful only, or are compared by no test. Spec: f01-cli-and-print R4, R8, R9.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/cli/version-operand-positions.json` and `tests/fixtures/cli/short-version-help-precedence.json`, when each recorded invocation runs, then stdout, stderr and the exit status equal the recording after the substitutions of ADR 0001 and ADR 0003. Verify: a test at the executable seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/cli/combined-short-and-verbose-forms.json`, `tests/fixtures/cli/combined-continue-prompt.json`, `tests/fixtures/cli/parser-short-and-unknown.json` and `tests/fixtures/cli/attached-value-and-subcommand-option-shapes.json`, when each recorded invocation runs, then stdout, stderr and the exit status equal the recording, `--verbose=1`, `-vx` and `mcp --verison` included. Verify: a test at the executable seam compares the four fixtures.
- [ ] AC3 Given `tests/fixtures/cli/sdk-url-duplicates.json`, when the recorded invocation runs, then stdout, stderr and the exit status equal the recording, with the substitution of ADR 0022. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R4 and R8 and R9 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. The existing tests that pin these shapes as non-successful stay as guards until the comparing tests replace them.

## Scope

Owns: cli/parser-fixtures.
Touches shared: the root parser (changed only where a recording differs).
Out of scope: the effect of a hidden option, which belongs to the family of its subject (R9 owns the parse and the check messages only).

## Hints (may be stale)

The existing pins are in `apps/cli/tests/cli_root.rs`; the fixtures are under `tests/fixtures/cli/`.

## Open questions

None.
