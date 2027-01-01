# 0034. Apply --fallback-model and the per-model effort cap in print mode without a notice

- Status: accepted
- Date: 2026-12-08
- Decided by: under owner delegation, as an owner ruling
- Kind: parity
- Deviates from reference: no
- Spec: f05/R36
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D31 in the wave 7 report.

The CLI-arguments characterization's wave 7 fixtures for the Turn-bounds ticket record two changes the comparator makes to a print Turn without saying so in text mode (evidence `2eb218ce-ff2c-49c0-a152-13b2819b9e38` for both):

- [`--fallback-model` after 529](../../tests/fixtures/print/fallback-model-after-529.json). After the third consecutive 529 on the main model, the comparator sends the Turn to the fallback model 10–13 ms later, with no wait, in a request built for that model (its own `max_tokens`, default effort and beta list). It prints the reply with empty stderr and exits 0. Text mode says nothing of the switch. The session file records `system/model_fallback`, and with `--output-format json` the result's `modelUsage` is keyed only by the model that answered. Two 529s followed by a reply cause no fallback. A fallback equal to the main model gives the repeated-529 message and exit 1.
- [`--effort`](../../tests/fixtures/print/effort-levels.json). `--effort xhigh` with `claude-sonnet-4-6` sends `high`, with no warning on stderr; `max` is sent unchanged.

Both fixtures' `multiProvider` notes cite the Turn-bounds ticket's rule against a silent reroute and against an unsupported option reported as applied, and the [register](../specs/2026-12-18-f05-turns-and-streaming/research/register.md) said no ADR decides the difference.

## Decision

- **Parity.** In print text mode, Ryuzi applies `--fallback-model` and the per-model effort cap as the comparator does, with no notice on stdout or stderr: the same trigger and timing, a request built for the fallback Model, and a level the Model does not take replaced as the Model's own levels say.
- **Visible to programs.** The JSON result's `modelUsage` keys name the Model actually used, so the change stays visible to programs.
- **Catalog data stays the Provider's.** Which levels a Model takes, what replaces a level it does not take, and the fallback Model's request parameters come from the Provider's listing or Provider settings, never from a table in Ryuzi ([ADR 0001](0001-parity-contract.md)). The fallback selector resolves like any other ([ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md)).
- **Consent is unchanged.** `--fallback-model` is an explicit option, so applying it is not the implicit reroute that F05 and the Turn-bounds ticket rule out. A fallback Model on a Provider other than the Turn's stays under the design's history dispatch rule and [ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md)'s headless rule; this decision removes only the notice.

Rationale: the option is the user's own instruction for this case. Scripts that read text output see the same bytes as with the comparator, and a notice would add bytes they do not expect. The JSON result already names the model that answered, so programs can tell. The cap sends a level the Provider accepts instead of one that would fail the Turn.

**Amended 2026-12-16 (owner ruling: effort follows the comparator's own rule).** What was wrong: in print mode the levels were known only from `modelSettings` in the user's settings, and a Provider's listing reached the effort table only through the shell's Model picker; in a fresh profile neither exists, so `--effort` was refused for every Model with `Effort not supported for <name>`. The rule now, for the Provider `anthropic` and Model IDs beginning `claude-`, when neither settings nor a listing names any level (settings and listings still win): the levels are `low`, `medium`, `high`, `xhigh` and `max` (`med` is an alias of `medium`); the 3.x Models, Opus 4 and 4.1, Sonnet 4 and 4.5 and Haiku 4.5 take no effort; Opus 4.5, Opus 4.6 and Sonnet 4.6 lack `xhigh`, and Opus 4.5 lacks `max`; a level a Model lacks is sent as `high` with no text. A Model that takes no effort gets no effort member in the request and no refusal in print mode: the run goes on, as `tests/fixtures/print/effort-and-budget.json` records. The text `Effort not supported for <name>` remains only as a row of the Model picker. Models of other Providers keep the earlier behaviour. When the user names no level and neither settings nor a listing gives a default, the Model's built-in default is sent: `medium` for Opus 5.5, Sonnet 5.5, Haiku 5.5, Fable 5.2 and Mythos 5.2, `xhigh` for Opus 4.7, `high` for every other Model that takes effort (`tests/fixtures/print/effort-levels.json` records `medium` for the Opus Model with no option). On a subscription with adaptive thinking, `high` is the last resort when no default is known. The warning for an unknown value ends `Valid values: low, medium, high, xhigh, max.` as recorded. Evidence: the rule was read from the comparator's own program (static reading of its effort module, the same in the original executable and in the extracted modules), and agrees with the two recordings named; a Model ID on that Provider that does not begin `claude-` stays without levels, which differs from the comparator and is left open.

**Amended 2027-01-01 (a list, and a Model that is not available).** `--fallback-model` and `fallbackModel` name Models in order, and the option wins over the setting. A Turn goes on with the next one after the third consecutive overload, and also when a Model is not found, denied or blocked, or answers with an error that is not retried, before any content. Text output says nothing, as before. The shell shows the comparator's row with the reason. Every Model of the list belongs to the Turn's Provider, and the consent rule above stays. Kind: parity.

## Options not chosen

None recorded.

## Consequences

- The Turn-bounds ticket's Delivery line ("No silent retry, reroute or unsupported option reported as applied") reads with this decision: applying the fallback or the cap silently is parity. Reporting a level as applied when the Provider did not apply it is still ruled out. The spec's F05 row ("no implicit reroute") is unchanged.
- The fixtures' `multiProvider` notes are superseded where they say the Turn-bounds ticket requires a report. The register's fallback and effort rows point here.
- The session file's `model_fallback` record belongs to the session entries (M3). Interactive fallback and `--max-budget-usd`'s cost basis are not decided here.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
