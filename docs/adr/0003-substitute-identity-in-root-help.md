# 0003. Substitute Ryuzi's identity span by span in root help

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: parity, with identity substitution; invoking a row that names another vendor's product or hosted service is a deliberate difference.
- Deviates from reference: yes: identity spans of root help are substituted, and options that name a hosted service report it unavailable
- Spec: f01/R1; f01/R2
- Amends: none
- Amended by: 0022
- Superseded by: none

## Context

[Root help](../../tests/fixtures/cli/root-help.json) has 66 option rows and 19 command rows. The [parity decision](0001-parity-contract.md) substitutes the product name, executable and instruction file, but 11 spans in 10 rows (`identity.undecided`) name the comparator's environment variables, profile path, credential store, model aliases or account plan, or another vendor's product or hosted service. The CLI query work prints them in the comparator's wording.

## Decision

Ryuzi keeps every comparator option and command row, with the same parsing, order, alignment and wrapping rules, and substitutes identity span by span:

| Row | Comparator span | Ryuzi wording |
| --- | --- | --- |
| `--bare`, `--safe-mode` | `CLAUDE_CODE_SIMPLE=1`, `CLAUDE_CODE_SAFE_MODE=1` | `RYUZI_SIMPLE=1`, `RYUZI_SAFE_MODE=1` ([ADR 0004](0004-own-profile-and-environment-namespace.md)) |
| `purge` | `~/.claude.json` | `~/.ryuzi.json` (ADR 0004) |
| `--bare` | "Anthropic auth is strictly ANTHROPIC_API_KEY or apiKeyHelper via --settings (OAuth and keychain are never read). Third-party providers (Bedrock/Vertex/Foundry) use their own credentials." | Wording that names Ryuzi's own credential store ([ADR 0002](0002-user-bound-credentials.md)) |
| `--chrome`, `--no-chrome`, `--desktop` | "Claude in Chrome", "Claude Desktop app" | Neutral wording such as "browser integration" and "desktop app handoff" |
| `--cloud`, `--environment` | "claude.ai/code URL", "(ccpool_...)" | Neutral wording such as "hosted session" and "hosted environment ID" |
| `--model` | "Use an alias for the latest model (e.g. 'fable', 'opus', or 'sonnet') or a model's full name." | Describes "a provider catalog model ID or provider::model-id" |
| `setup-token` | "Claude subscription" | "an account plan" |

## Options not chosen

None recorded.

## Consequences

- Substituted spans change row widths, so rows re-wrap under the recorded layout rule. The line count can differ from the comparator's 315 lines piped and 183 at 120 columns.
- Invoking `--chrome`, `--no-chrome`, `--desktop`, `--cloud` or `--environment` reports the capability unavailable until a Ryuzi counterpart exists. This is an accepted difference under F13 (browser, desktop) or F14 (hosted session, environment); the message, stream and status are fixed with those entries. [ADR 0022](0022-substitute-hosted-service-spans-in-hidden-option-messages.md) fixes them for `--cloud` and `--environment`, and extends this substitution to the messages of options hidden from help.
- The `--environment` row describes a self-hosted environment registered with the comparator's hosted cloud-session service. The span is that service's ID prefix, so the neutral wording names the ID without it.
- Model aliases exist only through a Provider catalog or user configuration (ADR 0001). Ryuzi has no built-in alias.
- Implementation is a later cycle of the CLI query work. Until then root help and `-h` print the comparator's wording in these 10 rows, and those rows are not done (the CLI query work).
- On 2026-12-07, as an owner edit, the `setup-token` wording became "an account plan", so the row reads "(requires an account plan)".

## Evidence

Source: D1 in the wave 1 and wave 2 reports.
