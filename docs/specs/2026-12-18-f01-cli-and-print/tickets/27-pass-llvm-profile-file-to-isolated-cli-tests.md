---
id: f01-cli-and-print/27
type: task
title: "Isolated CLI tests pass LLVM_PROFILE_FILE to the executable"
status: ready-for-agent
blocked_by: []
covers: []
areas: [cli-tests/coverage]
size: XS
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Isolated CLI tests pass LLVM_PROFILE_FILE to the executable

## Outcome

Coverage runs collect the executable's profile from piped and pseudo-console launches, including runs that clear the parent environment.

## Why

F01 exercises process entry on both paths ([f01-cli-and-print R1 and R2](../spec.md#requirements)). This task enables coverage of those tests. It changes no product behaviour and delivers no requirement of its own.

## Interfaces

Consumes (exists at this ticket's base):
- The isolated `FreshDirs` and `Probe` launch environments (existing).
Produces:
- The parent's optional `LLVM_PROFILE_FILE` value in each tested child process.

## Acceptance criteria

- [ ] AC1 With `LLVM_PROFILE_FILE` set to a scratch path containing spaces and `%p.profraw`, `FreshDirs::command` and `Probe::run_piped_with` pass the exact value to the child. Verify: compare the child environments against the parent value for both piped launches.
- [ ] AC2 The pseudo-console scenario inherits `LLVM_PROFILE_FILE` through `inheritEnv`. Verify: inspect the generated scenario and confirm that an instrumented executable writes its profile at the selected location.
- [ ] AC3 With the variable unset, all three children omit it. With it set, an unrelated parent marker still stays out and the scratch home and temporary directories remain in effect. Verify: repeat the environment checks with the marker in both runs.

## Test seam

Use a synthetic parent environment and an isolated child that reports only the named test values. No comparator recording is needed because coverage collection belongs to the test harness.

## Scope

Owns: cli-tests/coverage.
Touches shared: the launch helpers for the CLI test suite.
Out of scope: product environment variables, production child processes and the coverage toolchain.

## Hints (may be stale)

Check `FreshDirs::environment` in `apps/cli/tests/common/mod.rs` and both the piped allowlist and the scenario in `apps/cli/tests/common/shell.rs`.

## Open questions

None.
