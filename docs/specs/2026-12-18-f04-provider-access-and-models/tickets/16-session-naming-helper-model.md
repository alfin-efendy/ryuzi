---
id: f04-provider-access-and-models/16
type: story
title: "The helper Model that names the Session matches its recordings"
status: draft
blocked_by: [15]
covers: [R27]
areas: [selection/helper-model]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The helper Model that names the Session matches its recordings

## Outcome

A helper Model, chosen by the helper variable of the Anthropic Provider, receives the Session-naming request and is not the Model of the conversation. Demo path: set `ANTHROPIC_SMALL_FAST_MODEL`, submit one prompt in the shell and compare the naming request with the fixture.

## Why

Row R27 is measured: no test compares the session-naming request with `tests/fixtures/selection/session-naming-key-form-120x40.json` and `tests/fixtures/selection/session-naming-helper-variables-120x40.json`. Spec: f04-provider-access-and-models R27.

The recordings decide only part of what Ryuzi builds. The reference picks the helper Model from the form of the API key (a `claude-haiku-5-5` request for a key of the form `sk-ant-api…`, the main Model for the other forms and for `ANTHROPIC_AUTH_TOKEN`), and from `ANTHROPIC_SMALL_FAST_MODEL` and then `ANTHROPIC_DEFAULT_HAIKU_MODEL`. ADR 0007 decides the Ryuzi side: after a submitted prompt a title request may go only to the Active Model's Provider, using that Provider's configured helper Model, and without one the title is derived locally. Ryuzi has no built-in Model (ADR 0001), so the key-form rule has no counterpart: with no helper variable set, no naming request is sent for any key form or for a token. ADR 0042 sets the precedence of the two variables (`ANTHROPIC_SMALL_FAST_MODEL` first), and both keep their names as Provider-owned variables (ADR 0004).

## Interfaces

Consumes (exists at this ticket's base):
- The reading of the default-Model variables as aliases and picker rows, as the recordings hold them (from 15)
- The helper request that names a Session after the first submitted prompt and stores the reply's title (delivered by f06-sessions-and-history/05, a ticket of another spec: it must have landed, so this ticket stays a draft until then)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `ANTHROPIC_SMALL_FAST_MODEL` set to an ID and each key form of the fixture's dummy keys, when one prompt is submitted in the shell, then one naming request goes to the Anthropic Provider before the turn request, with that ID unchanged as `model`, no tools, an `output_config.format` of type `json_schema` whose schema requires a string `title` and forbids other properties, no `thinking`, and one message of role `user`. Verify: a test at the recording endpoint compares those members with the "interactive" cases of `session-naming-helper-variables-120x40.json` (the Model, the tools, `thinking`) and with the `outputConfig.format` and `messageRoles` of `session-naming-key-form-120x40.json`.
- [ ] AC2 Given only `ANTHROPIC_DEFAULT_HAIKU_MODEL`, then the same request goes to that ID, and given both variables, `ANTHROPIC_SMALL_FAST_MODEL` wins (ADR 0042). Verify: a test at the recording endpoint, third case.
- [ ] AC3 Given a helper variable, then the turn request keeps the Active Model, and print mode sends no naming request. Verify: a test at the recording endpoint compares the turn request's `model` and counts the requests of a print run.
- [ ] AC4 Given no helper variable, whatever the key form or a bearer token, then no naming request is sent and the title is derived locally (ADR 0007), where the reference sends one to `claude-haiku-5-5` or to the main Model. Verify: a test at the recording endpoint counts the requests for the cases of `session-naming-key-form-120x40.json`.
- [ ] AC5 The ledger row of R27 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Scope

Owns: selection/helper-model.
Touches shared: none.
Out of scope: the instruction text of the naming request, which is Ryuzi's own wording to the same behaviour (ADR 0025), so no test compares it; the fixtures' `effort`, `max_tokens` and `anthropic-beta` values, which follow the Model's own rules (17, 21, 24); the naming request of a prompt after the first (no recording holds it); how the reply's title is stored and shown (F06, R16).

## Open questions

- Which ticket sends the naming request? f06-sessions-and-history/05 (R16) builds the helper request and stores the title, and this ticket only changes which Model it names. This ticket waits until that one has landed. Recommended answer: keep the split, and add 05's landing as the condition to make this ticket `ready-for-agent`.
