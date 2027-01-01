# 0020. Require a configured Model in print mode, and report what no catalog gives as zero

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: deliberate difference.
- Deviates from reference: yes: Ryuzi has no built-in default Model, and print mode requires a configured one
- Spec: f04/R32; f04/R26; f04/R39
- Amends: none
- Amended by: 0037; 0045; 0108
- Superseded by: none

## Context

Without a model from `--model`, settings or the environment, the comparator answers `-p` with a built-in default. With an API key, that default is `claude-opus-5-5` ([JSON result](../../tests/fixtures/print/json-result.json) `identity.undecided.model`, evidence `4bbb8509-d3d0-4291-8ccb-4461aa699fe5`). [ADR 0001](0001-parity-contract.md) gives Ryuzi no built-in model list. The print result work reads the model from `ANTHROPIC_MODEL`. Without it, the print result work prints the generic `ryuzi: unsupported invocation` and exits 1. In the print result work's parity check (`82576cf7-0da2-4423-ab29-e6cf5d66786c`) the stdin-text and JSON-result entries match only with `ANTHROPIC_MODEL` set on both sides.

Several JSON result values come from the comparator's built-in catalog and price list. For `claude-opus-5-5` its `modelUsage` entry has `contextWindow` 1000000, `maxOutputTokens` 128000, `provider` `"firstParty"` and `costBasis` `"list"`. `costUSD` and `total_cost_usd` are 0.00014800000000000002. `fast_mode_state` is `"off"` and `fast_mode_disabled_reason` is `"sdk_opt_in_required"`. By static reading, `costBasis` takes `"list"`, `"managed"` or `"unknown"`, and `"unknown"` means that no pricing row and no built-in price matched the model.

## Decision

- Ryuzi has no built-in default Model. Print mode takes its Model from `--model`, from the `model` setting or from `ANTHROPIC_MODEL`, in the comparator's precedence: [`ANTHROPIC_MODEL` over settings](../../tests/fixtures/selection/env-model-120x40.json), and [local over project over user](../../tests/fixtures/settings/model-precedence-print.json).
- Without any of them, print mode writes one line to stderr, nothing to stdout, sends no request and exits 1. The line is `Error: No model is configured. Pass --model, set "model" in settings, or set ANTHROPIC_MODEL.` It replaces `ryuzi: unsupported invocation` for this case. The input errors (no input, whitespace only) are still reported first.
- Reading `ANTHROPIC_MODEL` before M2 is accepted. The variable belongs to the Anthropic Provider, so it keeps its name under [ADR 0004](0004-own-profile-and-environment-namespace.md); it is not a product `CLAUDE_` variable. Until M2, print mode's Provider is the Anthropic adapter configured from the environment ([ADR 0008](0008-print-source-uses-the-anthropic-adapter.md)).
- The JSON result keeps every key and every JSON type. A value Ryuzi cannot derive is its type's zero value:
  - `total_cost_usd` and `modelUsage.<model>.costUSD` are 0.
  - `contextWindow` and `maxOutputTokens` come from the Provider's model listing when the listing reports them; otherwise they are 0.
  - `modelUsage.<model>.provider` is the Provider's ID in Ryuzi's Provider registry (`anthropic`, `openai`, `ollama`, `opencode`).
  - `costBasis` is `"unknown"`, the comparator's own value for a model with no known price.
  - `fast_mode_state` and `fast_mode_disabled_reason` keep the comparator's values with fast mode off, `"off"` and `"sdk_opt_in_required"`. Fast mode is a feature hosted by the comparator's vendor, so this is a deliberate difference.

Rationale: a default model would be a built-in list of one, and would send the prompt to a destination the user did not choose. A clear line costs a scripted caller nothing more than the generic refusal, and it says how to fix the call. Keeping every key and type keeps parsers of the comparator's result working. A zero, `"unknown"` or the comparator's fast-mode-off values say "not known" or "not in use" in the comparator's own terms, without a made-up price or limit.

**Amended 2027-01-01 (`ANTHROPIC_DEFAULT_MODEL`).** The variable sets what `default` means. Where neither `--model`, a `model` setting nor `ANTHROPIC_MODEL` names a Model, print mode takes the one it names, last in the order. It is the user's own configuration and no built-in default. Without it the line above stays.

**Amended 2027-01-01 (fast mode in the result).** From f04-provider-access-and-models/23 on Ryuzi can turn fast mode on for an Anthropic Model. `fast_mode_state` and `fast_mode_disabled_reason` then say what the request carried, in the comparator's values. They stay `"off"` and `"sdk_opt_in_required"` where fast mode is not on.

## Options not chosen

None recorded.

## Consequences

- The print result work's next cycle adds the line and the no-model test. It also changes `maxOutputTokens` from 32000 to 0. The 32000 is the `max_tokens` Ryuzi sends, not a value from a model listing, and the print result work reads no listing. `--model` and the `model` setting in print mode need their own scoped cycles of the print result work. Until those cycles, the line still names them as the ways to configure a Model.
- A `model` from the settings of an untrusted workspace still follows [ADR 0006](0006-ignore-untrusted-routing-settings-in-print-mode.md).
- `canonicalModel` stays the Model ID as sent: under ADR 0001 the ID, shown unchanged, is the only name Ryuzi has for a Model.
- Under the fixtures' literal environment (`ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` only), the comparator answers and Ryuzi prints this line. That case is this deliberate difference, not a mismatch. Parity checks of the print result work's model entries set a Model on both sides.
- [ADR 0014](0014-providers-and-subscription-login.md)'s registry has Anthropic, OpenAI and OpenCode Free. Under [ADR 0017](0017-live-proof-against-a-local-ollama-server.md) a local Ollama server is reached through the Anthropic or OpenAI Provider, so those results report `anthropic` or `openai`. `ollama` applies only if the registry gains an Ollama Provider of its own.
- A Provider whose listing reports neither limit gives 0 for both. Ryuzi never fills them from a table of its own.
- This decision does not cover the comparator's `[claude-code:unrecognized_model]` stderr line for a model outside its catalog, which the print result work recorded.
- Owner edit, 2026-12-08: [ADR 0037](0037-keep-protocol-keys-and-substitute-product-values.md) (D34) extends the rule above to stream-json `system/init`. Every key stays with its order and type, `claude_code_version` holds Ryuzi's version, `apiKeySource` names the source Ryuzi used, and each vendor feature key takes the value that describes Ryuzi: the comparator's own value with the feature off or unavailable, as for fast mode here, else its type's zero value. `modelUsage` for an `anthropic::<id>` Model is keyed by the bare ID sent.
- Owner edit, 2026-12-09: [ADR 0045](0045-write-nothing-before-an-input-error.md) (D43) applies the same rule to files. Ryuzi writes no home git ignore rule before the no-input, whitespace-only or stream-json `--verbose` error, where the comparator writes one.

## Evidence

Source: D18 in the wave 4 report.
