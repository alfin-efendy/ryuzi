---
id: f05-turns-and-streaming/19
type: story
title: "A 400 is sent again as the reference resends it"
status: draft               # waits for the answer to the open question below
blocked_by: []
covers: [R29]
areas: [turn/bad-request]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A 400 is sent again as the reference resends it

## Outcome

A 400 on the main request is sent again without beta features, and without earlier thinking where the reference drops it, before the Turn ends with the 400 message. `RYUZI_DISABLE_REPLAYED_THINKING_PROBE` turns the resend without thinking off. Demo path: run the new tests and see each recorded request sequence pass.

## Why

Two fixtures are compared by no test, and Ryuzi does not read the variable. Both fixtures hold the sequence of 2.1.337, and the harness's mock Provider stands at a base URL of its own, where the reference has changed it since: after a 400 that explains nothing it sends the request once more, and then leaves the optional features off until `/clear` (changelog 2.1.347). A 403 that names a beta header is answered without that header (changelog 2.1.348), and `tests/fixtures/terminal/error-placeholder-120x40.json` holds a resend after a 403 and seven after a 422, which no ticket had. Spec: f05-turns-and-streaming R29. The variable is the reference's `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE`, which ADR 0004 renames.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/bad-request-output.json`, when the Provider answers 400, then the resends and the output equal the recording: six requests and stdout of 46 bytes (text) or `api_error_status` 400, `api_error_type` `invalid_request_error`, `terminal_reason` `api_error` and `is_error` true (json) with exit status 1 when every request is answered 400, and a second request, the text `ERROR_RECOVERED` plus LF, `terminal_reason` `completed` and exit status 0 when the first 400 is followed by a reply. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/error-400-120x40.json`, when a 400 answers every main request, then the resends equal the recording (no wait between them, every request to the same destination), the row `∷ API Error: 400 mock-provider: invalid request` stays under the prompt, and the Turn ends with no retry row and no completion row. Verify: a test at the interactive seam compares the fixture.
- [ ] AC3 The reference's behaviour for `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE` set and unset, with the requests that follow a 400 over a conversation whose earlier reply holds a thinking block, is recorded as a fixture beside the existing ones, through the measuring harness (the pinned reference build 2.1.358 in print mode against the loopback mock Provider, by the rules in `stock/TASK-HEADER.md` of the owner's probe folder). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given each recorded setting of the variable, with Ryuzi's test setting `RYUZI_DISABLE_REPLAYED_THINKING_PROBE` where the recording sets `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE`, then the requests sent equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 The requests of 2.1.358 are recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode and in the shell, at a base URL of the user's own: after a 400 that explains nothing, once and on every request; after a 403 whose message names a beta header that the request carries; after a 422; and the next prompt of the same Session and the first one after `/clear`. Each request is held with its `anthropic-beta` header and its optional members. Verify: manual: the new fixture tests/fixtures/print/refused-request-resends.json exists, names the reference build, and `make docs-check` accepts it. Where it differs from the two fixtures of AC1 and AC2, it decides.
- [ ] AC6 Given a refusal that names a beta header, or one of the optional features that a request holds, then the next request lacks it, the rest of the Session goes without it until `/clear`, and a request that holds nothing optional is sent once. No resend goes to another Provider, and none follows streamed content (ADR 0009). Verify: a test at the executable seam with `--betas` and one with a synthetic Claude account compare the fixture.
- [ ] AC7 The ledger row of R29 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

Requests are compared by model, stream flag, the resend's changes and the functional text. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters.

## Scope

Owns: turn/bad-request.
Touches shared: the request builder (the beta list and the thinking blocks).
Out of scope: the retry waits (R22, delivered), the rows of a 403 and a 422 (18), and a refusal of pictures (32).

## Hints (may be stale)

The existing test is `apps/cli/src/adapters/input/tui/tests.rs::a_request_answered_with_400_shows_the_api_error`. The reference's state machine for the thinking resend is `Lqt` in chunk-apeq4vjx.js: it sends the request again once, then without the earlier thinking blocks, and only for a conversation that holds a `thinking` or `redacted_thinking` block.

## Open questions

- What does Ryuzi drop at each step of the 400 resend, and does it apply to Providers other than Anthropic? The recording drops, in order, the `thinking-token-count` beta, the `thinking-display-updates` beta with `display: updates`, the `dangerous-tool-use` beta with the `safeguards` field, and the `advanced-tool-use` beta with the deferred tools (eight requests interactively, six in print mode). Ryuzi sends no `safeguards` field (ADR 0025), and its beta list and tool list are its own adapter's. AC1 and AC2 are restated once this is answered.
