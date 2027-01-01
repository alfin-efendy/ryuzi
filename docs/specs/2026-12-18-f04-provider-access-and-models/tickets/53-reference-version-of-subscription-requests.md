---
id: f04-provider-access-and-models/53
type: story
title: "The requests of a Claude subscription name the version that Ryuzi follows"
status: ready-for-agent
blocked_by: []
covers: [R47]
areas: [subscriptions/reference-version]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 53: The requests of a Claude subscription name the version that Ryuzi follows

## Outcome

The requests that Ryuzi sends with a Claude subscription name version 2.1.358 of the reference, with the header values and beta values of that version. The version stands in one constant, which every other part of Ryuzi that needs the parity version reads. Demo path: run `ryuzi -p` with a synthetic Claude account against the recording endpoint and compare the head of the request with the recording of 2.1.358.

## Why

The reference moved to 2.1.358 (product-parity/D50, ADR 0103), and `crates/ryuzi-engine/src/comparator.rs` still holds 2.1.337. The module is the one home of these values (ADR 0071), and the requests of a subscription carry them under ADR 0017. Two users of the constant need the same number: the subscription's requests, and a plugin's `engines` range (ADR 0046, f10-extensions-and-hooks/27). Spec: f04-provider-access-and-models R47.

Where the version goes today, by a search of the code:

- `VERSION`: the `cc_version` part of the billing text in the system prompt, and the build mark that is computed from it (`crates/ryuzi-engine/src/adapters/output/anthropic/subscription.rs`).
- `USER_AGENT`: the requests for a reply, the list of Models, the account's start data, the usage and plan pages, and the sign-in, renewal and sign-out (`crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs`).
- `SDK_PACKAGE_VERSION` and `RUNTIME_VERSION`: two `x-stainless` headers of the request for a reply.

A request with an API key, and one to any other Provider, holds none of them.

Static reading of the two builds, which the recording confirms or corrects: the strings of 2.1.358 still hold `0.128.0`, `v26.12.1` and every beta value that `select_plan_beta` sends. They hold five dated beta values that the modules of 2.1.337 lack (`message-threads-2026-12-01`, `tool-call-token-2026-12-09`, `eager-harp-2026-12-17`, `cyber-verification-status-2026-10-26` and `evaluate-safeguards-tool-host-2026-12-17`). The changelog names one more beta header for cloud platforms and the vendor's gateway only (2.1.347), and `cc_entrypoint` in `metadata.user_id` for requests through a gateway (2.1.346).

## Interfaces

Consumes (exists at this ticket's base):
- The identity module of the Anthropic Provider with its golden tests, and the guard `wire_identity_stays_home` (existing, ADR 0071).
- A synthetic Claude subscription account at a loopback Provider in the tests (existing, `apps/cli/tests/terminal_account_switch.rs`).
Produces (exact; the one user outside this spec is f10-extensions-and-hooks/27):
- `comparator::VERSION` in `crates/ryuzi-engine/src/comparator.rs`, with the value `2.1.358`: the parity version that the root spec names.

## Acceptance criteria

- [ ] AC1 The head and the optional members of the reference's requests are recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, without an account: `CLAUDE_CODE_OAUTH_TOKEN` set to a token that is not real, no API key and the loopback mock Provider, in print mode with the newest Opus, Sonnet, Haiku and Fable, with one tool round and with a helper request. The fixture holds the names of the headers in their order, `User-Agent`, the `x-stainless` values, the `anthropic-beta` list of each Model, and the form of the billing text with its computed parts left out. The same run is made with the harness's 2.1.337, and the fixture names each difference. Verify: manual: the new fixture tests/fixtures/access/subscription-request-head.json exists, names both builds, and `make docs-check` accepts it. When the token does not lead to a subscription's request at a loopback address, the fixture says so, and the values come from the strings of 2.1.358.
- [ ] AC2 Given the recording, then the constants of `crates/ryuzi-engine/src/comparator.rs` hold the values of 2.1.358, and each request listed above sends them. Verify: the golden tests beside the identity module, and `user_agent_matches_the_comparator_build` with the new number.
- [ ] AC3 Given the recorded beta lists, then `select_plan_beta` sends the values of 2.1.358 for each Model and each shape of a request. A value that belongs to a feature which Ryuzi's request does not hold is left out (ADR 0037), and the pull request names each one. Verify: the unit tests of the selection compare the fixture.
- [ ] AC4 Given a request with an API key, one to a base URL of the user's own with a key, and one to OpenAI, Antigravity or OpenCode, then it is the same as before. Verify: the golden tests of those Providers stay green without an edit.
- [ ] AC5 No place of the code states the old version as the one that Ryuzi follows. The pinned texts in `registered_claude_stream_ignores_gateway_headers_and_api_key`, `registered_claude_lists_and_probes_with_bearer_only` and the test client of `crates/ryuzi-engine/src/adapters/output/plan/tests.rs` read the constant, and `tools/implementation-workflow/driver.mjs` tells its agents the version that the root spec names. What says where a fact was measured keeps its number: the fixtures, the tests that compare a recorded screen, the comments that name 2.1.337, and the signed sample in `plan_signing_replaces_only_the_billing_placeholder`, whose expected mark belongs to its text. Verify: a search for the old number in `crates`, `apps` and `tools` finds only those, and the pull request lists them.
- [ ] AC6 The change is merged after one live reply: with the owner's go-ahead, one synthetic prompt on the cheapest Claude Model of his subscription gets a reply, and `ryuzi usage` reads the account's windows. Verify: manual: the pull request names the Model, the two statuses and the date, and holds no token and no account ID.
- [ ] AC7 The ledger row of R47 names the new tests as proof and loses this gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the functional members of each request are observed on the endpoint. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared. The live reply is AS6.

## Edge cases to pin

- The next move of the version changes one constant, one fixture and the values that the fixture shows to differ.
- A plugin whose `engines` range excludes 2.1.358 is f10-extensions-and-hooks/27's case. When that ticket lands first, it adds no second constant and compares with this one.

## Scope

Owns: subscriptions/reference-version.
Touches shared: the identity module of the Anthropic Provider, which 24 also changes.
Out of scope: the `User-Agent` of a programmatic client (f11-peer-and-control-protocols/44), `ANTHROPIC_BETAS` and the switch that drops beta values (24), the paths below `/v1/messages/` (05), and the client values of the ChatGPT, Antigravity and OpenCode Providers, which have versions of their own.

## Open questions

None.
