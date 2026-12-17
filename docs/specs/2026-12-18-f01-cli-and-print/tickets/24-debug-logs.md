---
id: f01-cli-and-print/24
type: story
title: "Print writes debug logs and debug lines on stderr"
status: ready-for-agent
blocked_by: []
covers: [R45, R46]
areas: [debug/log]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: Print writes debug logs and debug lines on stderr

## Outcome

`-d`/`--debug [filter]`, `--debug-file <path>` and the debug environment variables write debug logs filtered by category, and `-d2e`/`--debug-to-stderr` writes the debug lines on stderr. Stdout and the exit status stay as they are without the option. Demo path: run `ryuzi -p --debug-to-stderr` with a prompt on stdin and read the debug lines on stderr.

## Why

Ryuzi accepts the debug options and writes no debug log. Spec: f01-cli-and-print R45, R46.

## Interfaces

Consumes (exists at this ticket's base):
- The parse of `-d <filter>`, which `tests/fixtures/cli/parser-short-and-unknown.json` records (existing).
Produces (exact, because 25 builds on it):
- `the debug log writer that --debug turns on`: `-d`/`--debug [filter]`, `--debug-file <path>` and the debug environment variables write it, and `-d2e`/`--debug-to-stderr` sends its lines to stderr

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/debug-to-stderr.json` and `tests/fixtures/print/debug-to-stderr-argument.json`, when each recorded invocation runs, then stderr carries debug lines of the recorded shape, and stdout and the exit status equal those of the run without the option. Verify: a test at the executable seam compares both fixtures.
- [ ] AC2 The reference's behaviour for `--debug [filter]` with a category filter, `--debug-file <path>`, and the debug environment variables is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given the recordings of AC2, when the same invocations run in Ryuzi, then the log holds the recorded categories and only the filtered ones, and stdout is unchanged. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger rows of R45 and R46 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Debug lines carry run-dependent values, so the comparison masks them as the fixtures record.

## Scope

Owns: debug/log.
Touches shared: none.
Out of scope: the `/debug` command (25).

## Hints (may be stale)

The stdout-closed test in `apps/cli/tests/print.rs` is a guard for stdout.

## Open questions

None.
