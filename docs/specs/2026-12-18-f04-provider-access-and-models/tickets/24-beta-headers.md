---
id: f04-provider-access-and-models/24
type: story
title: "The beta variables add headers to the Provider's requests"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [access/beta-headers]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The beta variables add headers to the Provider's requests

## Outcome

The beta variables add headers to the Provider's requests as the reference does. Demo path: run `ryuzi -p` with `ANTHROPIC_BETAS` set against the mock Provider and read the `anthropic-beta` header at the recording endpoint.

## Why

Row R40 is partial: `--betas` and `ANTHROPIC_CUSTOM_HEADERS` are delivered and proven, and Ryuzi reads none of the other items that `research/surface.md` gives to R40. An extra body that turns thinking off is a special case: a Model that takes it runs, Sonnet 5.6 refuses `disabled` and `between_tools` (changelog 2.1.354), and the short helper requests must not fail because of it (changelog 2.1.352). An `inference_geo` of the extra body also goes with the status summary of a sub-agent and the name of a background Session since 2.1.354, and both take the Session's Model where the small Model is Haiku 4.5 (changelog 2.1.354). Spec: f04-provider-access-and-models R40.

## Interfaces

Consumes (exists at this ticket's base):
- The Anthropic request head and its `anthropic-beta` selection, with `--betas` and `ANTHROPIC_CUSTOM_HEADERS` already applied (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the four open items of `research/surface.md` that name R40 is recorded as a fixture beside the existing ones. The items are `ANTHROPIC_BETAS`, `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS`, `CLAUDE_CODE_EXTRA_BODY` and `CLAUDE_CODE_EXTRA_METADATA`. `CLAUDE_CODE_EXTRA_BODY` is also recorded with `{"thinking":{"type":"disabled"}}` on a Model that takes it and on `claude-sonnet-5-6`, in a run that calls WebFetch and in one with a prompt hook, with the requests of the conversation and of the helper, and with `{"inference_geo":"us"}` in a run whose background sub-agent is given a status summary, with the small Model set to Haiku 4.5 and to another. The recording is made in print mode through the comparator probe harness: a scripted mock Provider on loopback, an API key that is not real, no sign-in and nothing read from the user's home (`tools/mock-provider/README.md`). The raw capture stays outside the repository and the fixture names its evidence ID. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when `ANTHROPIC_BETAS` or `RYUZI_DISABLE_EXPERIMENTAL_BETAS` is set, then the `anthropic-beta` header equals the recording, and when `RYUZI_EXTRA_BODY` or `RYUZI_EXTRA_METADATA` is set, then the request body members equal the recording. With the comparator's name (`CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS`, `CLAUDE_CODE_EXTRA_BODY` or `CLAUDE_CODE_EXTRA_METADATA`) set instead, the request is as with no variable set, because Ryuzi reads `RYUZI_<X>` and never `CLAUDE_*` (ADR 0004). `ANTHROPIC_BETAS` is Provider-owned and keeps its name. Verify: a test per variable at the recording endpoint compares its fixture, and a second case of the same test sets the comparator's name.
- [ ] AC3 Given `RYUZI_EXTRA_BODY` with thinking turned off, then the request of the conversation carries it as recorded, the helper requests of WebFetch and of a prompt hook equal the recording and succeed, and a Model that refuses it ends the Turn with the Provider's message. Given `RYUZI_EXTRA_BODY` with `inference_geo`, then the requests for a sub-agent's status summary and for the name of a background Session carry it as recorded, where Ryuzi makes such a request (f12-background-and-delegated-work R22 and R55). Verify: a test at the recording endpoint compares the fixture, with a mock Provider that refuses the member for one Model.
- [ ] AC4 The ledger row of R40 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. The fields compared are functional: header names and values, and the body members the variables add.

## Edge cases to pin

- A value of `ANTHROPIC_BETAS` that repeats a flag Ryuzi already sends.
- `--betas` and `ANTHROPIC_BETAS` set together.
- A body from `RYUZI_EXTRA_BODY` that is not a JSON object: the recorded refusal.

## Scope

Owns: access/beta-headers.
Touches shared: the beta selection in the Anthropic module that holds wire identity (ADR 0071), which tickets 22 and 23 also read.
Out of scope: `ANTHROPIC_CUSTOM_HEADERS` and `--betas` (delivered, proven by the tests in the ledger row), and the headers of the MCP client (F11).

## Hints (may be stale)

The beta selection is `select_plan_beta` in `crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs`. The guard test `wire_identity_stays_home` fails when header text appears outside the identity modules.

## Open questions

None.
