---
id: f05-turns-and-streaming/20
type: story
title: "The retry variables and the retry watchdog set the retries and the waits"
status: ready-for-agent
blocked_by: [16]
covers: [R30, R31]
areas: [turn/retry-variables]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: The retry variables and the retry watchdog set the retries and the waits

## Outcome

`CLAUDE_CODE_MAX_RETRIES`, the overload retry variables and the retry watchdog variables set the number of retries and the waits as the reference clamps and applies them, and an unattended Turn waits through usage and model limits up to the maximum. Demo path: run the new tests and see each recorded wait sequence pass.

## Why

One fixture records the header cap and Ryuzi reads none of the variables, and nothing records the watchdog. Spec: f05-turns-and-streaming R30, R31.

## Interfaces

Consumes (exists at this ticket's base):
- `the consecutive-overload rule` (from 16)
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/retry-header-cap.json`, when the overload retry variables raise the delay cap, then the waits equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 The reference's behaviour for `CLAUDE_CODE_MAX_RETRIES` set to a value, to zero and to an invalid value, with the number of retries and the clamp is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 The reference's behaviour for each retry watchdog variable, in an unattended print Turn that meets a usage limit and a model limit is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given each recorded variable, then the number of requests, the waits and the exit status equal the recording, within the backoff rule's ranges. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 The ledger rows of R30 and R31 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. Waits are compared by ranges.

## Scope

Owns: turn/retry-variables.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the limits).
Out of scope: the headers (16) and the fallback Model (23).

## Hints (may be stale)

The reference's variable names are in chunk-apeq4vjx.js.

## Open questions

None.
