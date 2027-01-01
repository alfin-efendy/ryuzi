---
id: f04-provider-access-and-models/22
type: story
title: "Thinking is turned on, off or adaptive, with a token budget"
status: ready-for-agent
blocked_by: []
covers: [R38]
areas: [thinking/mode]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Thinking is turned on, off or adaptive, with a token budget

## Outcome

Thinking is turned on, off or adaptive, and its token budget set, by `--thinking`, `--max-thinking-tokens`, the `alwaysThinkingEnabled` setting and the thinking variables. Demo path: run `ryuzi -p` with `--thinking disabled` against the mock Provider and read the `thinking` member of the Messages request.

## Why

Row R38 is unmeasured: nothing records thinking on or off or its budget, and Ryuzi refuses an invocation that uses `--thinking` or `--max-thinking-tokens` (`ryuzi: unsupported invocation`). Two changes of the reference are measured with it: `ultrathink` also counts in a prompt that starts with a file path (changelog 2.1.353), and with newer Models the word runs its Turn at the effort `xhigh`, where 2.1.337 added a sentence to the request. The changelog of 2.1.347 says the second for Bedrock, Google Cloud and the vendor's gateway only, so the recording decides what holds on Anthropic's own API. Spec: f04-provider-access-and-models R38 (the display of thinking is F05's).

## Interfaces

Consumes (exists at this ticket's base):
- The Anthropic adapter's Messages request builder, which already sends a `thinking` member chosen by the Model (existing).
- The print option parser, which refuses `--thinking` and `--max-thinking-tokens` today (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the eight items of `research/surface.md` that name R38 is recorded as a fixture beside the existing ones. The items are `--thinking` (with `enabled`, `adaptive` and `disabled`), `--max-thinking-tokens`, `alwaysThinkingEnabled`, `MAX_THINKING_TOKENS`, `CLAUDE_CODE_DISABLE_THINKING`, `CLAUDE_CODE_DISABLE_ADAPTIVE_THINKING`, `CLAUDE_CODE_DISABLE_ULTRATHINK` and `DISABLE_INTERLEAVED_THINKING`. The recording is made in print mode on 2.1.358, on at least one Model that takes adaptive thinking, one that takes a token budget and one of the 5.6 Models, and the fixture names the Models. It goes through the comparator probe harness: a scripted mock Provider on loopback, no sign-in and nothing read from the user's home (`tools/mock-provider/README.md`). The raw capture stays outside the repository and the fixture names its evidence ID. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each of the eight sources is set, then the Messages request's `thinking` member (its `type` and, where recorded, its `budget_tokens`) and the thinking flags of its `anthropic-beta` header equal the recording, and `--thinking` and `--max-thinking-tokens` no longer end in `ryuzi: unsupported invocation`. A prompt with the word `ultrathink`, with and without the variable that turns it off, and one that starts with a file path before the word, is part of the recording, with the `output_config.effort` and the added text of its request and of the request after it. The members `ultrathink_available` and `ultrathink_typed_raises` of `system/init`, which Ryuzi writes as false today, equal the recording. Verify: a test per source at the recording endpoint compares its fixture.
- [ ] AC3 Given `RYUZI_DISABLE_THINKING` (the comparator's `CLAUDE_CODE_DISABLE_THINKING`), `RYUZI_DISABLE_ADAPTIVE_THINKING` or `RYUZI_DISABLE_ULTRATHINK` set, then the request is as the recording shows for the comparator's name, and with the `CLAUDE_CODE_` name set instead the request is as with no variable set (ADR 0004). `MAX_THINKING_TOKENS` and `DISABLE_INTERLEAVED_THINKING` keep their names. Verify: a test per variable at the recording endpoint.
- [ ] AC4 The ledger row of R38 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. The options are observed at AS1. The fields compared are the functional ones: the Model, the `thinking` member and the beta flags. Any guidance prose that the reference adds to a request for `ultrathink` is Ryuzi's own wording to the same behaviour (ADR 0025, ADR 0079), so a test compares the facts it carries and not its words.

## Edge cases to pin

- A `--thinking` value outside `enabled`, `adaptive` and `disabled`: the recorded refusal.
- `--max-thinking-tokens` outside print mode: the reference's help says it works only with `--print`, so the recording shows what happens.
- A Model that rejects `thinking: disabled`: the adapter's existing retry with the type the error names stays as it is (`anthropic.rs`, `Thinking::required`).

## Scope

Owns: thinking/mode.
Touches shared: the option parser (two options), and the beta selection in the Anthropic module that holds wire identity (ADR 0071).
Out of scope: `--thinking-display` and `showThinkingSummaries` (F05), the thinking row of `/config` (F09), the keybinding `chat:thinkingToggle` (F02), and the request of any Provider other than Anthropic: no recording covers it, and this ticket changes no other adapter (product-parity D4).

## Hints (may be stale)

The request builder is in `crates/ryuzi-engine/src/adapters/output/anthropic.rs` (`thinking_for`, `plan_thinking_for`). The beta selection is in `crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs`, and the guard test `wire_identity_stays_home` fails when wire text appears elsewhere. The options are parsed in `apps/cli/src/adapters/input/cli.rs`.

## Open questions

None.
