# Apply --fallback-model and the per-model effort cap in print mode without a notice

Accepted 2026-12-08 under owner delegation, as an owner ruling. Source: D31 in the [wave 7 report](../../.scratch/full-product/waves/w7.md#decisions). Kind: parity.

C01's wave 7 fixtures for P10 record two changes the comparator makes to a print Turn without saying so in text mode (evidence `2eb218ce-ff2c-49c0-a152-13b2819b9e38` for both):

- [`--fallback-model` after 529](../../fixtures/print/fallback-model-after-529.json). After the third consecutive 529 on the main model, the comparator sends the Turn to the fallback model 10–13 ms later, with no wait, in a request built for that model (its own `max_tokens`, default effort and beta list). It prints the reply with empty stderr and exits 0. Text mode says nothing of the switch. The session file records `system/model_fallback`, and with `--output-format json` the result's `modelUsage` is keyed only by the model that answered. Two 529s followed by a reply cause no fallback. A fallback equal to the main model gives the repeated-529 message and exit 1.
- [`--effort`](../../fixtures/print/effort-levels.json). `--effort xhigh` with `claude-sonnet-4-6` sends `high`, with no warning on stderr; `max` is sent unchanged.

Both fixtures' `multiProvider` notes cite [P10](../../.scratch/full-product/issues/24-bound-and-interrupt-a-turn.md)'s rule against a silent reroute and against an unsupported option reported as applied, and the [register](../../plans/compatibility-register.md) said no ADR decides the difference.

- **Parity.** In print text mode, Ryuzi applies `--fallback-model` and the per-model effort cap as the comparator does, with no notice on stdout or stderr: the same trigger and timing, a request built for the fallback Model, and a level the Model does not take replaced as the Model's own levels say.
- **Visible to programs.** The JSON result's `modelUsage` keys name the Model actually used, so the change stays visible to programs.
- **Catalog data stays the Provider's.** Which levels a Model takes, what replaces a level it does not take, and the fallback Model's request parameters come from the Provider's listing or Provider settings, never from a table in Ryuzi ([ADR 0001](0001-parity-contract.md)). The fallback selector resolves like any other ([ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md)).
- **Consent is unchanged.** `--fallback-model` is an explicit option, so applying it is not the implicit reroute that F05 and P10 rule out. A fallback Model on a Provider other than the Turn's stays under the design's history dispatch rule and [ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md)'s headless rule; this decision removes only the notice.

Rationale: the option is the user's own instruction for this case. Scripts that read text output see the same bytes as with the comparator, and a notice would add bytes they do not expect. The JSON result already names the model that answered, so programs can tell. The cap sends a level the Provider accepts instead of one that would fail the Turn.

## Consequences

- P10's Delivery line ("No silent retry, reroute or unsupported option reported as applied") reads with this decision: applying the fallback or the cap silently is parity. Reporting a level as applied when the Provider did not apply it is still ruled out. The spec's F05 row ("no implicit reroute") is unchanged.
- The fixtures' `multiProvider` notes are superseded where they say P10 requires a report. The register's fallback and effort rows point here.
- The session file's `model_fallback` record belongs to the session entries (M3). Interactive fallback, a comma-separated fallback list and `--max-budget-usd`'s cost basis are not decided here.
