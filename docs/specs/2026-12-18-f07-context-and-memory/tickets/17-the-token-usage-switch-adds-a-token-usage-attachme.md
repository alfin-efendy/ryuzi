---
id: f07-context-and-memory/17
type: story
title: "The token usage switch adds a token usage attachment"
status: ready-for-agent
blocked_by: []
covers: [R27]
areas: [context/token-usage]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The token usage switch adds a token usage attachment

## Outcome

With `RYUZI_ENABLE_TOKEN_USAGE_ATTACHMENT` set, the context of a request carries a token usage attachment that gives the tokens used, the window and the tokens remaining. Without the variable it carries none. Demo path: set the variable, run two Turns in print mode and read the second request.

## Why

Nothing records the attachment, and Ryuzi sends none. The comparator builds it as `{type: "token_usage", used, total, remaining}` only when `CLAUDE_CODE_ENABLE_TOKEN_USAGE_ATTACHMENT` is set, with `total` from the Model's window (by static reading less the output reserve, which the recording decides) and `used` from the usage of the conversation so far; Ryuzi names the variable under ADR 0004. Spec: f07-context-and-memory R27.

## Interfaces

Consumes (exists at this ticket's base):
- The usage that Ryuzi keeps of the last response, and the Model's context window that `/context` shows (existing).
- The attachment slots of the first and later user messages (existing).
Produces (exact, because no other ticket builds on it):
- Nothing.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.358 run offline in print mode, when two Turns run through print `launches` that share one profile, once with `CLAUDE_CODE_ENABLE_TOKEN_USAGE_ATTACHMENT=1` and once without it, then the observations are recorded in the new fixture tests/fixtures/context/token-usage-attachment-print.json. Each request records where the token usage attachment sits in the messages, its text, and the usage figures that the mock Provider returned. Verify: the file exists with the members of `tests/fixtures/context/file-mentions-more-print.json`, and `make docs-check` exits 0.
- [ ] AC2 Given that fixture, when Ryuzi runs the same Turns with `RYUZI_ENABLE_TOKEN_USAGE_ATTACHMENT=1`, then each request carries the attachment in the recorded place, and its used, total and remaining counts equal the recording. Where the text is a short functional message it equals the recording after the identity substitution of ADR 0003, and where it is longer prose the three counts are compared and the words are Ryuzi's own (ADR 0025). Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the same fixture, when the variable is not set, then no request carries an attachment. Verify: the same test.
- [ ] AC4 The ledger row of R27 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The recording is made through the harness's print cases with `launches`, `env`, the loopback mock Provider, a dummy key and no sign-in. The existing tests of the area stay as guards.

## Scope

Owns: context/token-usage.
Touches shared: none.
Out of scope: the task budget reminder (F05). The window set by `--autocompact` and `/autocompact` (f07-context-and-memory/25): this ticket records and builds the window of the default setting.

## Open questions

None.
