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

- [ ] AC1 The reference's behaviour for the `fallbackModel` setting and for each fallback variable in print mode, and for a fallback in an interactive Turn at 120x40, is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. The variables are `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK`, `CLAUDE_CODE_NO_MODEL_FALLBACK` and `FALLBACK_FOR_ALL_PRIMARY_MODELS`. For each of them the fixture records the difference it makes under the harness, or that it makes none, and the interactive recording shows the row the Turn draws when the fallback applies. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded fallback case, when Ryuzi runs it with each variable under its Ryuzi name (`RYUZI_DISABLE_MODEL_ACCESS_FALLBACK` and `RYUZI_NO_MODEL_FALLBACK`, by ADR 0004), then the Model of every request, the output, the keys of `modelUsage`, the token counts of the usage per Model and the exit status equal the recording, and the interactive frames equal the recording. The cost and limit values that ADR 0020 sets (`costUSD` 0, `contextWindow` 0, `maxOutputTokens` 0, `costBasis` `unknown`) replace the recorded ones. A text that names a variable (the recording's `CLAUDE_CODE_NO_MODEL_FALLBACK is set: …`) names the Ryuzi variable (ADR 0003, ADR 0004). Verify: a test at the executable seam and one at the interactive seam compare the fixtures.
- [ ] AC3 The reference's behaviour for a refused reply, with and without each refusal variable (`CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK`, `CLAUDE_CODE_DISABLE_REFUSAL_RETRY` and `CLAUDE_CODE_REFUSAL_FALLBACK_CATCH_ALL`), is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. The fixture records each request after the refusal (its Model and the messages it adds or withdraws), the output and the exit status. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given each recorded refusal, when Ryuzi runs it with each refusal variable under its Ryuzi name (`RYUZI_DISABLE_REFUSAL_FALLBACK`, `RYUZI_DISABLE_REFUSAL_RETRY` and `RYUZI_REFUSAL_FALLBACK_CATCH_ALL`), then the requests (the retry or the fallback Model), the output and the exit status equal the recording. A short functional text that the reference adds to a request is compared verbatim, and a longer instruction to the Model is Ryuzi's own wording to the same behaviour (ADR 0025), compared by the facts it carries. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 Given a fallback or a refusal, then every request goes to the destination of the Turn or to the fallback Model the user named, nothing reroutes to another Provider, and a fallback Model on a Provider other than the Turn's is sent only under the consent rules of ADR 0034 and ADR 0010: a headless run refuses before dispatch. Verify: the same tests assert the destination of every request, and the existing `print_fallback_refuses_a_different_recipient_or_an_unsupported_list_before_dispatch` still passes.
- [ ] AC6 The ledger rows of R36 and R37 in `ledger.md` have the state `delivered` with the new test as proof and no gap, except that while the name of `FALLBACK_FOR_ALL_PRIMARY_MODELS` is open (Scope) they keep that one gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`. A run that the recording gives no `--model` gets `--model claude-opus-5-5` (ADR 0020). The existing `print_fallback_*` tests guard the three-overload fallback of ADR 0034 and are not edited.

## Edge cases to pin

- Two overloads followed by a reply cause no fallback, and a fallback equal to the main Model gives the repeated-529 message (ADR 0034).
- The fallback Model's request is built for that Model from the Provider's listing or settings, not from a table in Ryuzi (ADR 0034).

## Scope

Owns: turn/fallback-model.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the fallback switch).
Out of scope: the `--fallback-model` parsing and its checks, which are delivered, the record shape (f01/R34), and the Ryuzi name of `FALLBACK_FOR_ALL_PRIMARY_MODELS`, which ADR 0004 does not give (it names only `CLAUDE_CODE_` and `CLAUDE_` variables) and which waits for the owner. Until it is named, the ledger rows keep that one gap.

## Hints (may be stale)

The existing tests are the `print_fallback_*` tests in `apps/cli/tests/print.rs`. In the reference, `FALLBACK_FOR_ALL_PRIMARY_MODELS` widens the Models to which the third consecutive 529 applies (chunk-apeq4vjx.js), and `CLAUDE_CODE_NO_MODEL_FALLBACK` appears in the usage-credits consent flow (chunk-7pst6nva.js).

## Open questions

None.
