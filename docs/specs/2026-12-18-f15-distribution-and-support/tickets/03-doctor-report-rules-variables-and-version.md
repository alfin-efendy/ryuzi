---
id: f15-distribution-and-support/03
type: story
title: "The doctor report lists permission rule warnings, invalid variables and the version lines"
status: ready-for-agent
blocked_by: [02]
covers: [R3, R4, R6]
areas: [cli/doctor]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The doctor report lists permission rule warnings, invalid variables and the version lines

## Outcome

The report lists the permission rules that may not work as written, each environment variable whose value is invalid or over its limit (`BASH_MAX_OUTPUT_LENGTH`, `CLAUDE_CODE_MAX_OUTPUT_TOKENS`) with the reason, and the running version, the commit the build was made from, the platform and whether the search tool works. Demo path: run `ryuzi doctor` with an over-limit variable and a rule that cannot work.

## Why

R3, R4 and R6 are `unmeasured`: nothing records these parts of the reference's report. Spec: f15-distribution-and-support R3, R4, R6.

## Interfaces

Consumes (exists at this ticket's base):
- The report's section list and the fixture of ticket 02 (`apps/cli/src/adapters/input/cli/doctor.rs`).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build with a permission rule that may not work as written, an over-limit variable and the search tool present, when `doctor` runs, then its sections `Permission rules that may not work as written` and `Environment variables`, and its `Running:`, `Commit:`, `Platform:` and `Search:` lines are recorded as a fixture. Verify: the fixture exists and the ledger rows of R3, R4 and R6 name it.
- [ ] AC2 Given the same inputs, when `ryuzi doctor` runs, then each section and line follows the fixture under Ryuzi's names, and the commit is the build's own. Verify: a test in `apps/cli/tests/cli_doctor.rs` per section.
- [ ] AC3 Given a value within its limits, when `ryuzi doctor` runs, then the section is left out. Verify: a test in `apps/cli/tests/cli_doctor.rs`.
- [ ] AC4 The ledger rows of R3, R4 and R6 have the state `delivered` or `measured` with the new tests as proof. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile.

## Edge cases to pin

- A variable that is not a number, and one at exactly its limit.
- The search tool missing from the path.

## Scope

Owns: cli/doctor (rule warnings, variables, version lines).
Touches shared: `apps/cli/src/adapters/input/cli/doctor.rs`, changed by ticket 02 first.
Out of scope: the installation facts of the report (R7).

## Hints (may be stale)

The reference evidence is `chunk-4kzdaxvx.js`. Permission rule validity itself is F09's; this ticket lists what the rules check reports.

## Open questions

None.
