---
id: f07-context-and-memory/20
type: story
title: "The prompt cache lifetime follows its settings, variables and account"
status: ready-for-agent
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

Ryuzi already chooses the lifetime from two settings, five variables and the subscription's state (commits `2d61be608` and `ce6c4c3c5`), but no recording shows how the reference chooses, and no test compares the two. An agent file's own lifetime is not read. Spec: f07-context-and-memory R30.

## Interfaces

Consumes (exists at this ticket's base):
- The request builder, and `select_plan_beta`, which already adds `extended-cache-ttl-2025-04-11` for a marker whose `ttl` is `1h` (existing).
- The choice as it stands: `PromptCache` in `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs` and `prompt_cache_hours` in `crates/ryuzi-engine/src/adapters/output/settings.rs`. They read `FORCE_PROMPT_CACHING_5M`, `ENABLE_PROMPT_CACHING_1H`, the three `RYUZI_` lifetime variables, `promptCacheTtl` and `subagentPromptCacheTtl`, and give the main conversation of a Claude subscription 1 hour unless its usage is in overage (existing, `apps/cli/tests/provider_accounts.rs::print_subscription_cache_ttl`).
- Cache markers: `cache_control` of type `ephemeral` on `system[1]`, `system[2]` and on exactly one message block (from 18)
- `DISABLE_PROMPT_CACHING` and its five family variables, which leave a request with no marker (from 19)
Produces (exact, because 26 builds on it):
- The 1-hour prompt cache lifetime that `promptCacheTtl` and `RYUZI_PROMPT_CACHE_TTL` select, which 26 reads to arm the idle compaction.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when these cases run in print mode, then the `ttl` member of every marker and the `anthropic-beta` header of each request are recorded in a new fixture. The cases are no setting and no variable; the settings `promptCacheTtl` and `subagentPromptCacheTtl` set to `5m`, `1h` and one other text; the variables `CLAUDE_CODE_PROMPT_CACHE_TTL`, `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL` and `CLAUDE_CODE_MESSAGES_PROMPT_CACHE_TTL` set to `5m`, `1h` and one other text; `ENABLE_PROMPT_CACHING_1H` and `FORCE_PROMPT_CACHING_5M` alone; an agent file that sets its own lifetime; and the pairs that show which wins. Each case reads the main conversation's request, and the sub-agent's request after a scripted `Agent` call. Verify: the new fixture tests/fixtures/context/cache-lifetime-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases under its names, then the `ttl` of each marker and the `anthropic-beta` header equal the recording. The names are `RYUZI_PROMPT_CACHE_TTL`, `RYUZI_SUBAGENT_PROMPT_CACHE_TTL` and `RYUZI_MESSAGES_PROMPT_CACHE_TTL` for the three `CLAUDE_CODE_` variables, the same settings, and `ENABLE_PROMPT_CACHING_1H` and `FORCE_PROMPT_CACHING_5M` unchanged. With the comparator's `CLAUDE_CODE_` name set instead of its Ryuzi name, the request is as with no variable set (ADR 0004). Verify: a test at the executable seam compares the fixture, and a second case of the same test sets the comparator's name.
- [ ] AC3 Given none of the settings and variables and a Claude subscription, then the sources of the reference's default list (`repl_main_thread*`, `sdk`, `auto_mode`, `memdir_relevance`) get 1 hour unless the usage is in overage, and every other source and every other credential gets 5 minutes. The harness has no sign-in, so this is a static reading of `uWe`, and the fixture says so. Verify: a unit test pins the list, and `print_subscription_cache_ttl` stays green.
- [ ] AC4 The ledger row of R30 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `ENABLE_PROMPT_CACHING_1H_BEDROCK`, which the reference reads only on Amazon Bedrock, is no part of it: it waits with that platform (D22 of `../spec.md`, 32). Verify: `make docs-check` prints no failure for the family folder's ledger.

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

None.
