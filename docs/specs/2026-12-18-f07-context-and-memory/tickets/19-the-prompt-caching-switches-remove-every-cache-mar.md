---
id: f07-context-and-memory/19
type: story
title: "The prompt caching switches remove every cache marker"
status: ready-for-agent
blocked_by: [18]
covers: [R29]
areas: [context/cache-markers]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The prompt caching switches remove every cache marker

## Outcome

The general prompt caching switch and one switch per Model family remove every cache marker and send the environment message as a plain string. Demo path: run `ryuzi -p "Reply with one line."` with `DISABLE_PROMPT_CACHING=1` against the mock Provider, and read that no block of the request carries `cache_control`.

## Why

Ryuzi offers no switch that turns prompt caching off. Spec: f07-context-and-memory R29.

## Interfaces

Consumes (exists at this ticket's base):
- The request builder and its tests, as they stand (existing).
- Cache markers: `cache_control` of type `ephemeral` on `system[1]`, `system[2]` and on exactly one message block (from 18)
Produces (exact, because 20 builds on it):
- `DISABLE_PROMPT_CACHING`, `DISABLE_PROMPT_CACHING_HAIKU`, `DISABLE_PROMPT_CACHING_SONNET`, `DISABLE_PROMPT_CACHING_OPUS`, `DISABLE_PROMPT_CACHING_FABLE` and `DISABLE_PROMPT_CACHING_MYTHOS` are read under these names. Set to `1`, the general one leaves every request with no marker, and a family's one does so for a request whose Model is of that family. A request with no marker has no lifetime for 20 to give.

## Acceptance criteria

- [ ] AC1 Given the cases `DISABLE_PROMPT_CACHING=1`, `DISABLE_PROMPT_CACHING_OPUS=1` with an Opus request, `--model sonnet` with `DISABLE_PROMPT_CACHING_SONNET=1`, and the tool loop with `DISABLE_PROMPT_CACHING=1` of `tests/fixtures/context/message-cache-marker-print.json`, when Ryuzi runs them, then no block of any request carries `cache_control`, the system blocks included, and the environment message is a plain string with the baseline's text. Verify: a test at the executable seam compares the fixture's cases.
- [ ] AC2 Given the cases of the same fixture with the value `0`, with an empty value, with `DISABLE_PROMPT_CACHING_HAIKU`, `_SONNET`, `_FABLE` or `_MYTHOS` set to `1` on an Opus request, and with `DISABLE_PROMPT_CACHING_OPUS=1` on a `--model sonnet` request, when Ryuzi runs them, then the markers are those of the baseline. Verify: the same test.
- [ ] AC3 Given `tests/fixtures/context/cache-family-switches-print.json`, when each of its sixteen cases runs, then the request carries markers or none as recorded. Only a `1` for the request's own family (`haiku`, `sonnet` or `fable`) removes them, and the environment message is then a plain string. A `0`, an empty value and `DISABLE_PROMPT_CACHING_OPUS=1` leave the baseline. The four `mythos` cases keep the baseline markers, because `mythos` is not a recognized Model. Verify: a test at the executable seam compares the fixture. The stderr line of the `mythos` cases is F04's and is not compared.
- [ ] AC4 The ledger row of R29 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Edge cases to pin

- The reference reads `true`, `yes` and `on` in any case, trimmed, as the same as `1`, and `0`, an empty value and any other text as off (static reading: `staticReading.variables` of the first fixture). The recordings cover `1`, `0` and the empty value only, so a unit test pins the other words.

## Scope

Owns: context/cache-markers.
Touches shared: none.
Out of scope: the lifetime of the cache (20), and the Providers other than the Anthropic Messages route, whose requests carry no marker.

## Hints (may be stale)

The names keep the comparator's spelling. ADR 0004 renames only the `CLAUDE_CODE_` and `CLAUDE_` names, and the tickets of the other families read it the same way for a variable with no such prefix (f08 `BASH_DEFAULT_TIMEOUT_MS`, f04 `MAX_THINKING_TOKENS`). The recording's own `ryuziDifference.open` asks whether Ryuzi offers such a switch and under which name. The spec leaves the names to the builder (spec, Left to the builder), and the ledger row's gap text about an open owner question is cleared by AC4.

## Open questions

None.
