---
id: f08-actions-and-tools/43
type: story
title: "A run inside another sandbox trusts its folder and goes on through overloads"
status: ready-for-agent
blocked_by: []
covers: [R62]
areas: [sandbox/outer]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: A run inside another sandbox trusts its folder and goes on through overloads

## Outcome

A user who runs all of Ryuzi inside a sandbox of his own, such as a container, says so with `RYUZI_SANDBOXED=1`, and the folder counts as trusted. With `IS_SANDBOX=1`, three overloads in a row no longer end a Turn. Demo path: in a fresh profile start `ryuzi` with `RYUZI_SANDBOXED=1` in an untrusted folder and see the composer without a trust question.

## Why

The two variables need no sandbox of Ryuzi's own, so they do not wait for it (product-parity/D52). Ryuzi reads neither, and nothing records them. Spec: f08-actions-and-tools R62.

Static reading of 2.1.337, which the recording confirms or corrects. The strings of 2.1.358 hold both names.

- `CLAUDE_CODE_SANDBOXED`, a switch: the folder counts as trusted in the shell and in print mode, without a record of trust (`chunk-48dbct1s.js`, `TK`, `R0`, `SVn`). It is on the list of variables that a settings file's `env` cannot set (`chunk-3ttvc3vm.js`, `si`). By [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md) it is `RYUZI_SANDBOXED` in Ryuzi.
- `IS_SANDBOX`: a request that is answered with 529 three times in a row ends the Turn with `Repeated 529 Overloaded errors` where no fallback Model is named. With the variable the retries go on to their ordinary limit (`chunk-apeq4vjx.js`, `dEe=3`). It is no name of the vendor's, so it stays as it is (ADR 0004).

## Interfaces

Consumes (exists at this ticket's base):
- The trust check of the shell and of print mode, and the rule that three overloaded answers end a Turn, `crates/ryuzi-engine/src/domain/retry.rs::three_overloaded_answers_in_a_row_end_the_turn` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/inside-a-sandbox-print.json and its form at 120x40. `CLAUDE_CODE_SANDBOXED` is unset, `1`, `0` and empty, from the environment and from the `env` of a user and of a project file, in an untrusted folder whose project file holds an allow rule, an added directory and a SessionStart hook; the cases are a print run and a start of the shell, then a second start without the variable. `IS_SANDBOX` is unset, `1` and `0` in a print run whose mock answers every request with 529, with and without `--fallback-model`, on a Model for which the rule of three holds. Each case records the questions, the notices, the decision of a call that the rule allows, whether the hook ran, the profile's entries and the requests with their times. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given `RYUZI_SANDBOXED=1` in the environment and an untrusted folder, when the shell starts, then it asks no trust question, and the profile holds no new trust record. A later start without the variable asks. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given the same in print mode, then the project's allow rules, added directories, hooks and tool servers count as in a trusted folder, and no notice about trust is written. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given the variable in the `env` of any settings file, or only `CLAUDE_CODE_SANDBOXED` in the environment, then nothing changes. Verify: a test at the print seam for each.
- [ ] AC5 Given `IS_SANDBOX=1` and a Provider that stays overloaded, then the Turn goes on past the third answer and ends as recorded. With a fallback Model, and without the variable, it ends as today. Verify: a test at the print seam with a clock that the test moves.
- [ ] AC6 The ledger row of R62 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Edge cases to pin

- The home folder, whose Yes lasts for one Session: the variable takes its place.
- In an untrusted folder Ryuzi withholds a project's values that change a request's destination or credentials (ADR 0006). With `RYUZI_SANDBOXED=1` the folder counts as trusted, so they apply.
- `IS_SANDBOX` also lets root use bypassPermissions on macOS and Linux (`chunk-6g6dmv9p.js`). That waits for the further platforms phase (product-parity/D16).

## Scope

Owns: sandbox/outer.
Touches shared: the trust check (F09) and the retry rule (F05).
Out of scope: a sandbox of Ryuzi's own (25), and the other retry variables (f05-turns-and-streaming/20).

## Open questions

None.
