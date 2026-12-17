---
id: f05-turns-and-streaming/23
type: story
title: "The fallback Model and refused replies match the reference"
status: ready-for-agent
blocked_by: [16]
covers: [R36, R37]
areas: [turn/fallback-model]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: The fallback Model and refused replies match the reference

## Outcome

`fallbackModel` and the fallback variables apply as the reference does, in print and in an interactive Turn, and a refused reply is retried or sent to a fallback Model unless the refusal variables turn it off. Demo path: run the new tests and see each recorded request sequence pass.

## Why

Ryuzi accepts `fallbackModel` without effect, reads none of the variables, and nothing records the interactive fallback or a refusal. Spec: f05-turns-and-streaming R36, R37.

## Interfaces

Consumes (exists at this ticket's base):
- `the consecutive-overload rule` (from 16)
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the `fallbackModel` setting and each fallback variable in print mode, and a fallback in an interactive Turn at 120x40 is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded fallback case, then the Model of every request, the output, the usage per Model and the exit status equal the recording. Verify: a test at the executable seam and one at the interactive seam compare the fixtures.
- [ ] AC3 The reference's behaviour for a refused reply, with and without each refusal variable is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given each recorded refusal, then the requests (the retry or the fallback Model), the output and the exit status equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 Given a fallback or a refusal, then every request goes to the destination of the Turn or to the fallback Model the user named, and nothing reroutes to another Provider. Verify: the same tests assert the destination of every request.
- [ ] AC6 The ledger rows of R36 and R37 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/fallback-model.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the fallback switch).
Out of scope: the `--fallback-model` parsing and its checks, which are delivered, and the record shape (f01/R34).

## Hints (may be stale)

The existing tests are the `print_fallback_*` tests in `apps/cli/tests/print.rs`.

## Open questions

None.
