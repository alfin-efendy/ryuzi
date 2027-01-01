---
id: f09-settings-and-policy/36
type: story
title: "A numeric variable reads its unit as the reference does"
status: ready-for-agent
blocked_by: []
covers: [R4]
areas: [settings/numeric-variables]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: A numeric variable reads its unit as the reference does

## Outcome

`BASH_MAX_TIMEOUT_MS=64k` means 64000, and a duration such as `60s` is ignored in place of being read as 60. Every numeric variable of Ryuzi follows one rule. Demo path: set a token limit to `64k` and read the request.

## Why

2.1.339: numeric variables dropped a unit, so "`64k` now means 64000, and durations like `60s` are ignored instead of read as 60". Ryuzi reads its numbers in several places, and the one for Bash takes the digits at the start, as JavaScript's `parseInt` does (`leading_integer` in `crates/ryuzi-engine/src/application/tools/bash.rs`), so `60s` is 60 ms there. Spec: f09-settings-and-policy R4, which owns variables set through `env` as well.

## Interfaces

Consumes (exists at this ticket's base):
- The readers of Ryuzi's numeric variables, one in each family (existing).
Produces (exact, because other families read their variables through it):
- One function that reads a numeric variable, and says when a value is ignored.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/numeric-variables-print.json with two variables whose effect a request or a result shows, `BASH_MAX_TIMEOUT_MS` and `CLAUDE_CODE_MAX_OUTPUT_TOKENS`, at `64k`, `64K`, `1m`, `1.5k`, `60s`, `5min`, `64 k`, `64000`, `+64000`, `-1`, `0x10`, `1e3`, `64000abc` and an empty text, from the process and from `env` in the user settings. Each case records the number in force and any warning. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each value, then Ryuzi uses or ignores it as recorded, from both places, and warns where the recording warns. Verify: a test at the print seam compares the fixture, and a table test of the function holds every value.
- [ ] AC3 Given every numeric `RYUZI_` variable and every unprefixed one that Ryuzi reads today, then it is read through the function. Verify: a search of the code finds no other reading of a number from a variable, and the pull request lists the ones it changed and any that keeps a rule of its own, with its fixture.
- [ ] AC4 Given a value that works today, such as `2000`, then nothing changes. Verify: the suite is green.
- [ ] AC5 The ledger row of R4 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Edge cases to pin

- `ENABLE_TOOL_SEARCH=auto:50` and `OTEL_*` values are no plain numbers and keep their own readers.

## Scope

Owns: settings/numeric-variables.
Touches shared: one call in each family's reader.
Out of scope: numbers in settings files, and the values of options.

## Open questions

None.
