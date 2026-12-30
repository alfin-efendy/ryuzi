---
id: f07-context-and-memory/20
type: story
title: "The prompt cache lifetime follows its settings, variables and account"
status: draft
blocked_by: [19]
covers: [R30]
areas: [context/cache-markers]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: The prompt cache lifetime follows its settings, variables and account

## Outcome

The prompt cache lifetime of the main conversation and of sub-agents is 5 minutes or 1 hour, chosen as the reference chooses. Demo path: run `ryuzi -p "Reply with one line."` with `RYUZI_PROMPT_CACHE_TTL` set to `1h` against the mock Provider, and read the `ttl` member of the markers.

## Why

Nothing records the lifetime choice, and Ryuzi reads none of its settings or variables. Spec: f07-context-and-memory R30.

## Interfaces

Consumes (exists at this ticket's base):
- The request builder, and `select_plan_beta`, which already adds `extended-cache-ttl-2025-04-11` for a marker whose `ttl` is `1h` (existing).
- Cache markers: `cache_control` of type `ephemeral` on `system[1]`, `system[2]` and on exactly one message block (from 18)
- `DISABLE_PROMPT_CACHING` and its five family variables, which leave a request with no marker (from 19)
Produces (exact, because 26 builds on it):
- The 1-hour prompt cache lifetime that `promptCacheTtl` and `RYUZI_PROMPT_CACHE_TTL` select, which 26 reads to arm the idle compaction.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when these cases run in print mode, then the `ttl` member of every marker and the `anthropic-beta` header of each request are recorded in a new fixture. The cases are no setting and no variable; the settings `promptCacheTtl` and `subagentPromptCacheTtl` set to `5m`, `1h` and one other text; the variables `CLAUDE_CODE_PROMPT_CACHE_TTL`, `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL` and `CLAUDE_CODE_MESSAGES_PROMPT_CACHE_TTL` set to `5m`, `1h` and one other text; `ENABLE_PROMPT_CACHING_1H` and `FORCE_PROMPT_CACHING_5M` alone; and the pairs that show which wins. Each case reads the main conversation's request, and the sub-agent's request after a scripted `Agent` call. Verify: the new fixture tests/fixtures/context/cache-lifetime-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases under its names, then the `ttl` of each marker and the `anthropic-beta` header equal the recording. The names are `RYUZI_PROMPT_CACHE_TTL`, `RYUZI_SUBAGENT_PROMPT_CACHE_TTL` and `RYUZI_MESSAGES_PROMPT_CACHE_TTL` for the three `CLAUDE_CODE_` variables, the same settings, and `ENABLE_PROMPT_CACHING_1H` and `FORCE_PROMPT_CACHING_5M` unchanged. With the comparator's `CLAUDE_CODE_` name set instead of its Ryuzi name, the request is as with no variable set (ADR 0004). Verify: a test at the executable seam compares the fixture, and a second case of the same test sets the comparator's name.
- [ ] AC3 The ledger row of R30 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Edge cases to pin

- The reference chooses in this order (static reading, chunk-apeq4vjx.js, function `m6n`): `FORCE_PROMPT_CACHING_5M` gives 5 minutes, then the variable of the request's source, then the setting of the same source, then an agent's own front matter, then `ENABLE_PROMPT_CACHING_1H` gives 1 hour. A main-conversation request, which in print mode has the source `sdk`, reads the main variable and setting. A sub-agent's request reads the sub-agent ones. The recording confirms or corrects this order.
- With none of those set, the reference chooses by the account in function `uWe` of the same chunk: 5 minutes for an API key, 1 hour for a subscriber of the main conversation. The harness has no sign-in (rule 4 of `TASK-HEADER.md`), so no recording shows the subscriber case.

## Scope

Owns: context/cache-markers.
Touches shared: none.
Out of scope: a Provider's own cache limits (F04).

## Hints (may be stale)

Ticket 26 reads the lifetime from here and names `RYUZI_PROMPT_CACHE_TTL` and `promptCacheTtl`. Ticket 31 of this family describes how a vendor flag is seeded in the profile's saved flags, in case the harness needs one.

## Open questions

- How does Ryuzi apply the account part of the rule? The reference gives a subscriber 1 hour by default for the main conversation, unless the usage is in overage, and the list of sources comes from its vendor flag `tengu_prompt_cache_1h_config`. No recording can show it, and no ADR maps "subscriber" onto a Provider's account. The recommended answer: Ryuzi's Anthropic subscription sign-in (ADR 0014) counts as the subscriber, with the flag's default list (`repl_main_thread*`, `sdk`, `auto_mode`, `memdir_relevance`), and every other credential gets 5 minutes. A unit test then pins it from the source. Until it is answered, AC2 covers the settings and variables only.
- What does Ryuzi do with `ENABLE_PROMPT_CACHING_1H_BEDROCK`? The reference reads it only on its Amazon Bedrock platform (function `m6n`: `ve()==="bedrock"`), and Ryuzi has no Bedrock platform until f04 ticket 10. The recommended answer: leave it out of this ticket, keep R30 `partial` with the variable as its gap, and build it after f04/10.
