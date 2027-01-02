---
id: f05-turns-and-streaming/19
type: story
title: "A refused request is sent again without its optional features"
status: ready-for-agent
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

# 19: A refused request is sent again without its optional features

## Outcome

A request that the Provider refuses with a 400 or a 422 is sent again as the reference resends it, step by step without the optional features that it holds, and without earlier thinking where the reference drops it, before the Turn ends with the refusal's message. What an accepted resend dropped then stays off until `/clear`, and the shell says so. Demo path: refuse the first request of a synthetic Claude account with a 400 and read the reply of the second.

## Why

`tests/fixtures/print/bad-request-output.json` and `tests/fixtures/terminal/error-400-120x40.json` are compared by no test, and Ryuzi ends the Turn at the first refusal. Spec: f05-turns-and-streaming R29.

Both fixtures hold the sequence of 2.1.337, in which each request drops one optional feature more. The reference has changed it since:

- After a 400 that explains nothing, behind a gateway, it "retries once, then turns off optional API features until `/clear`" (changelog 2.1.347). The mock Provider of the harness stands at a base URL of its own, so the harness shows this.
- A 403 that names a new beta header no longer fails every message (changelog 2.1.348). `tests/fixtures/terminal/error-placeholder-120x40.json` holds a resend after a 403 and seven after a 422, which no ticket had.

2.1.358 is measured (`tests/fixtures/print/refused-request-resends.json`). For a 400 or a 422 that explains nothing it sends: the same request once more; then without `thinking-token-count`, `thinking-display-updates` with its `display`, and `context-management` with its member; then with optional betas off, which keeps `claude-code`, `interleaved-thinking` and `effort`, sends the tools whole and moves the system-role message into the user message (`p400-opus-always`). What Ryuzi drops follows from its own requests, and not from the reference's (spec D17):

| Step of 2.1.337, in its order | What Ryuzi's request holds of it |
|---|---|
| the `thinking-token-count` beta | a Claude subscription's request holds it |
| the `thinking-display-updates` beta with `display: updates` | nothing today; 04 may add a display |
| the `dangerous-tool-use` beta with the `safeguards` field | nothing (ADR 0025) |
| the `advanced-tool-use` beta with the deferred tools | a Claude subscription's request for Opus or Sonnet holds the beta value, and no request holds a deferred tool (ADR 0058) |

These are members of the Anthropic Messages form. The requests of OpenAI and Antigravity hold none of them.

## Interfaces

Consumes (exists at this ticket's base):
- The Messages request of each Provider with its beta list: Anthropic with a key, with a base URL of the user's own and with a Claude subscription, OpenCode Free and OpenCode Go (existing, ADR 0071).
- The resends that exist: another `thinking.type` that the refusal names, and a refused picture replaced by a text (existing, R29).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/print/refused-request-resends.json` holds the resends after a 400, a 422, a named beta header and a named member, over a thinking block, with own betas, and over the next prompts and `/clear`, from 2.1.358. Where it differs from the two fixtures of 2.1.337, it decides. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a 400 or a 422 that explains nothing, then Ryuzi sends the requests of the recording in their order, each to the same destination and with no wait between them, and each step drops what Ryuzi's own request holds of it. A step that would drop nothing is not sent. A resend that the recording makes without any change is sent too. Verify: a test at the executable seam compares every request with the first one, for a synthetic Claude account with Opus and with Haiku, for a key with `--betas` and for a key alone.
- [ ] AC3 Given every request is refused, then text output is the message `API Error: 400 …` of the fixtures with exit status 1, json has `api_error_status` 400, `api_error_type` `invalid_request_error`, `terminal_reason` `api_error` and `is_error` true, and the shell shows the row under the prompt with no retry row and no completion row. Given a later request gets a reply, then the output is that reply, `terminal_reason` is `completed` and the exit status is 0. Verify: a test at the executable seam and one at the interactive seam compare the outputs of the two fixtures. Their number of requests is the reference's own and is not compared.
- [ ] AC4 Given an unexplained refusal whose second or later step was accepted, then the next requests of the Session go without what it dropped, the row `∷ Optional API features are off after a refused request. /clear turns them back on.` is drawn, and the first request after `/clear` holds it again. Given the repeat was accepted, or no resend, then the next request holds everything. Given a beta header or a member that the refusal named, then it stays off also after `/clear`, with no row (`shell-default-403-beta`, `shell-400-beta`, `shell-400-member`). Verify: a test at the interactive seam with three prompts and `/clear`.
- [ ] AC5 Given a 403 that names a beta header of the request, or a refusal that names an optional member, then the next request lacks that one, and the rest stays. The header is read from the wording of `oneRefusalNamingAHeader`, in a 403 and in a 400. Given a 403 that names none, then nothing is sent again (`opus-403-none`). Verify: a test at the executable seam for each.
- [ ] AC6 Given a conversation with an earlier thinking block, then the resend without it equals the recording, and with `RYUZI_DISABLE_REPLAYED_THINKING_PROBE` it is not sent. The reference's own name for the variable changes nothing (ADR 0004). Verify: a test at the executable seam compares the fixture.
- [ ] AC7 Given OpenCode Free or OpenCode Go with a Model of the Messages form, then AC2 holds for its beta list. Given OpenAI, Antigravity or another form of OpenCode, then the request is sent once and the Turn ends with the message, as today. No resend goes to another Provider or another account, and none follows streamed content (ADR 0009). Verify: a test at the recording endpoint for each form.
- [ ] AC8 The ledger row of R29 in `ledger.md` names the new tests as proof, and its only gap is the refusal of pictures by a Model that takes none (32), when that is still open. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed at AS2 of the root spec, on conhost (ADR 0001), through the screen frames.

Requests are compared by Model, stream flag, the resend's changes and the functional text. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters.

## Edge cases to pin

- A refusal that names another `thinking.type` keeps its own resend, which comes first.
- A value that the user gave with `--betas` or `ANTHROPIC_BETAS` is never dropped. A 403 that names it ends the Turn (`betas-1m-always`, `betas-env-always`, `opus-403-betas-own`).
- With an API key the reference sends only `context-1m-2025-08-07` of the `--betas` values (`p400-betas-always`).
- A 403 that names `mid-conversation-tool-changes`, or a header in other words, gets no resend (`opus-403-beta-mid-conversation`, `opus-403-beta-plain-words`).
- A 400 that names a member that the reference does not know is answered by the one repeat (`p400-member-metadata`).
- The row of a refusal that ends the Turn leaves an empty composer after a 400 or a 422, and `Once fixed, send a message` after the 403 of `shell-default-403-none`.
- With no `--model`, the reference asks older Models after the last step (f04/19). The `opus-` cases name the Model.
- In auto mode the order is longer, because the request holds `safeguards` (`shell-400-refused-all`). Ryuzi sends none (ADR 0025).
- Over an earlier thinking block the order is: the repeat, the request without thinking, then the two steps with the thinking back (`think-opus-400-always`). A refusal that names the signature leaves the thinking out at once, also with the variable set.
- `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE` takes away the repeat and the request without thinking, also when the conversation holds no thinking block (`probe-off-400-always`).
- A refused resumed conversation adds `If other sessions work and this one keeps failing, start a new session.` to some of the messages (`think-opus-400-always`).
- A sub-agent's request follows the same steps. What the main request lost stays off for the sub-agent, and what a sub-agent's request lost stays on for the main requests (`sub-agent-after-400`, `sub-agent-400`). A helper's request is not recorded.

## Scope

Owns: turn/bad-request.
Touches shared: the request builder (the beta list and the thinking blocks).
Out of scope: the retry waits (R22, delivered), the rows of a 403 and a 422 (18), and a refusal of pictures (32).

## Hints (may be stale)

The existing test is `apps/cli/src/adapters/input/tui/tests.rs::a_request_answered_with_400_shows_the_api_error`. The reference's state machine for the thinking resend is `Lqt` in chunk-apeq4vjx.js: it sends the request again once, then without the earlier thinking blocks, and only for a conversation that holds a `thinking` or `redacted_thinking` block. The beta lists are `select_plan_beta` in `crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs` and `go_betas` in `crates/ryuzi-engine/src/adapters/output/opencode/identity.rs`.

## Open questions

None.
