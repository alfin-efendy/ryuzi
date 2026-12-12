# Report a reopened Session's running token counts in modelUsage

Accepted 2026-12-12 under owner delegation, as an owner ruling. Source: D47 (its second part) in the [wave 9 report](../../.scratch/full-product/waves/w9.md#decisions). Kind: parity for token counts. The cost members stay zero under [ADR 0020](0020-require-a-configured-model-in-print-mode.md).

Lane TIP-tools (evidence `a75c6c38-89e8-4545-ad7d-9918c8819caf`, at `4443b2d`) compared P13's reopen cases, each Turn answered with 12 input and 5 output tokens. On every reopened step the comparator's JSON result reports, in `modelUsage`, the Session's running token counts, restored from its cost-state record: `inputTokens` 24 and `outputTokens` 10 after two Turns, and `inputTokens` 36 after three. They come in its own key order, with `thinkingTokens` and the `cacheCreationEphemeral` keys. Ryuzi reports this run's counts (12 and 5) in its 14-key template ([P13-reopen-paths.json](../../.scratch/full-product/clearances/P13-reopen-paths.json), [P13-reopen-unknown-outcome.json](../../.scratch/full-product/clearances/P13-reopen-unknown-outcome.json) and [P13-torn-record.json](../../.scratch/full-product/clearances/P13-torn-record.json), each under `modelUsage`).

C06's fixtures record which Turns the comparator counts, in `total_cost_usd`:

- [print continue](../../fixtures/sessions/print-continue.json) and [print resume](../../fixtures/sessions/print-resume.json) report the Session's running total, while `usage` is this Turn's;
- in [a killed Action](../../fixtures/sessions/print-killed-action.json), the killed Turn adds no cost;
- in [a torn last record](../../fixtures/sessions/print-torn-record.json), the first Turn, whose cost-state line the tear removed, is not counted;
- [a fork](../../fixtures/sessions/print-fork.json) carries its parent's cost.

None of them records `modelUsage`'s token members or their key order.

**The ruling.** A reopened or continued Session's JSON result reports in `modelUsage` the Session's running token counts per Model, not this run's alone.

- Ryuzi restores them from the last valid usage record of its journal. That record is a Ryuzi record kind ([ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md), part 4).
- A run writes it when it completes a Turn. A killed Turn writes none, and a fork carries its parent's.
- `usage` stays this Turn's. `costUSD` and `total_cost_usd` stay 0.

The contract is which Turns the comparator counts in those five fixtures: a killed Turn adds nothing, a Turn whose cost-state line was torn away is not counted, and a fork carries its parent's total. Where the fixtures do not record `modelUsage`'s token members and key order, [C06](../../.scratch/full-product/issues/06-characterize-session-lifecycle.md) records them first. The restored entry's key order is not cleared before that.

Rationale: ADR 0020 zeroes only what Ryuzi cannot derive, and token counts can be derived.

## Consequences

- [P13](../../.scratch/full-product/issues/27-recover-a-session-without-repeating-an-action.md) delivers the usage record and the restored counts, and ticket 27 carries an unchecked Delivery item. C06 carries an unchecked Measurement item for the token members and key order of a reopened result.
- ADR 0020's zero cost is unchanged, and so is [ADR 0037](0037-keep-protocol-keys-and-substitute-product-values.md)'s keying of `modelUsage` by the ID sent to the Provider.
- The register's continue, resume, fork, killed-Action and torn-record rows point here.
