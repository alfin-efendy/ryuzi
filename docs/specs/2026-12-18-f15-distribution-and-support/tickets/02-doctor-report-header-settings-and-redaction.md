---
id: f15-distribution-and-support/02
type: story
title: "The doctor report follows the reference in its header, settings errors and redaction"
status: ready-for-agent
blocked_by: []
covers: [R1, R2, R5]
areas: [cli/doctor]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The doctor report follows the reference in its header, settings errors and redaction

## Outcome

`ryuzi doctor` prints the report in the reference's order: a header headed by the product's name, an `Invalid settings` section with each entry's file and path, error and `Suggested fix:` line, the warnings with their `Fix:` lines, and the closing `No installation issues found.` line when there is no warning. It reads the project settings of an untrusted workspace without a trust prompt, sends no request, and prints no credential, prompt or conversation. Demo path: run `ryuzi doctor` in a pipe in a folder with an invalid settings file and a synthetic secret.

## Why

R1, R2 and R5 are `partial`: the report is Ryuzi's own design and nothing records the reference's. Spec: f15-distribution-and-support R1, R2, R5 (product-parity/D11).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- The report's sections as one list that ticket 03 extends (`apps/cli/src/adapters/input/cli/doctor.rs`).

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run in a fresh profile with an invalid user settings file, no warning and an untrusted workspace with a project settings file, when `doctor` runs in a pipe, then its header, sections, order and closing line are recorded as a fixture, with the names that identify the product marked. Verify: the fixture and the measuring notes exist, and the ledger rows of R1, R2 and R5 name the fixture.
- [ ] AC2 Given the same folders, when `ryuzi doctor` runs, then its report has the reference's header, an `Invalid settings` section with the file, path, error and `Suggested fix:` line, and the closing line, under Ryuzi's names. Verify: a test in `apps/cli/tests/cli_doctor.rs` compares the report with the fixture.
- [ ] AC3 Given an untrusted workspace with a project settings file, when `ryuzi doctor` runs, then the report reads that file without a prompt and no request reaches a recording Provider. Verify: a test in `apps/cli/tests/cli_doctor.rs`.
- [ ] AC4 Given a user settings file that holds a synthetic secret, a Provider key in the environment, a prompt and a Session in the profile, when `ryuzi doctor` runs, then none of them appears in stdout or stderr, and a sensitive variable shows only as set or not set. Verify: a test in `apps/cli/tests/cli_doctor.rs`.
- [ ] AC5 The ledger rows of R1, R2 and R5 have the state `delivered` or `measured` with the new tests or the fixture as proof, and the gaps that remain are named. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile, with a recording Provider that fails on any request.

## Edge cases to pin

- A settings error is not a warning: the closing line is still printed.
- A section with nothing to say is left out; only the closing line is always present.
- The exit status of the report when a problem is found.

## Scope

Owns: cli/doctor (the header, the settings and warning sections, the closing line, redaction).
Touches shared: `apps/cli/src/adapters/input/cli/doctor.rs`, which ticket 03 also changes.
Out of scope: the sections of ticket 03, the installation facts (R7), the connectivity check (R8), `/doctor` (R11).

## Hints (may be stale)

The reference evidence is `chunk-4kzdaxvx.js` (the report builder) and `chunk-sk23fbq3.js` (the subcommand). The measuring rules of `AGENTS.md` apply, and the reference lies outside the repository, so this runs in a worktree. A live run that uses a sign-in needs the owner's go-ahead.

## Open questions

None.
