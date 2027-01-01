# 0009. Retry like the comparator before response content, and never re-send after content has streamed

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: parity for failures before response content and for the unknown-model request; deliberate difference after content has streamed.
- Deviates from reference: yes: no automatic re-send once any response content has streamed
- Spec: f05/R9; f05/R10
- Amends: none
- Amended by: 0062; 0101
- Superseded by: none

## Context

The comparator retries a 529 or 500 that arrives before streaming, to the same destination with a byte-identical request. Waits are min(500·2^(n−1), 32000) ms plus 0–25%, up to 10 retries ([retry before streaming](../../tests/fixtures/print/retry-before-stream.json)). A 401 is retried the same way: a persistent 401 makes 11 requests over about 3 minutes, then prints "Invalid API key · Fix external API key" and exits 1 ([invalid key](../../tests/fixtures/print/invalid-key-401.json)). After an unknown model's 404, it sends one non-streaming request to the same destination ([alias and unknown ID](../../tests/fixtures/selection/print-model-alias-and-unknown.json)). When the connection drops after HTTP 200 and a text delta, it re-sends the request once, discards the partial text and bills both attempts ([dropped connection](../../tests/fixtures/print/connection-dropped-mid-stream.json)). F05 in the acceptance spec requires no duplicate chargeable retry.

## Decision

- **Parity.** Ryuzi matches the comparator's retries for failures before any response content: 429, 5xx, 529 or overloaded, connection errors, and the 401 retry count. It also matches the single non-streaming request to the same destination after an unknown-model 404.
- **Deliberate difference.** No automatic re-send once any content has streamed. The Turn ends with exactly one terminal outcome.

Rationale: F05 forbids a duplicate chargeable retry, and a re-send after content has streamed repeats a request the Provider has already served.

**Amended 2026-12-16 (see 0062).** A subscription account's 401 gets exactly one refresh and one resend before any output, in a Combo and outside one; a 401 right after a refresh made for the same request is final (one refresh, one request), a refusal of the account that is not retried; the ChatGPT subscription follows this since the batch's last commit, as the Claude and Antigravity paths already did. In a Combo, a refusal proven to be of the account itself, on the Turn's first request and before any content, moves the Turn to the Combo's next target instead of being retried; an API key's 401 moves the Combo on at once only when its error names `authentication_error`, `invalid_api_key`, `invalid_token` or `token_expired`, and otherwise gets the normal retries above. After content, the rules above stand.

**Amended 2026-12-27 (see 0101).** Where the user turned it on in `/connect`, a request refused at its account's own limit before any content goes out again on another saved account of the same Provider. That is no retry and takes none of the count above.

**Amended 2027-01-01 (the continuation after a cut).** When the connection is cut at `content_block_stop`, the comparator sends a request that carries the partial reply and a reminder to go on ([stream endings](../../tests/fixtures/print/stream-endings-around-message-delta.json)). That request is new content and no re-send of the cut one, so Ryuzi sends it too. Every identical re-send after content has streamed stays forbidden. Kind: parity.

## Options not chosen

None recorded.

## Consequences

- Every retry goes to the same destination. A retry never reroutes ([ADR 0001](0001-parity-contract.md)).
- 429, connection errors before a response and `retry-after` headers were not measured. Parity for them waits on characterization.
- After content has streamed, a failure ends the Turn as failed, and retrying is a new explicit action ([interaction contract](../specs/2026-12-18-f05-turns-and-streaming/research/interaction-contract.md#transition-table)). The dropped-connection fixture is therefore a known difference; Ryuzi's output and exit status for it are fixed by the entry that implements it.
- The boundary for a failure after the response started but before its first content block is settled with that entry. Owner edit, 2026-12-08: a stream that ends normally with no content block is not a failure. [ADR 0039](0039-follow-up-a-reply-with-no-content-block.md) (D36) has Ryuzi send the comparator's follow-up request, which is not a retry under this decision.
- Owner edit, 2026-12-09: [ADR 0040](0040-build-the-retry-engine-in-p10.md) (D38) has the turn bounds work build the retry engine that delivers this decision's parity part, with the 401 display, the print-mode invalid key, the retries before streaming and the interrupts during a retry wait. The rules above are unchanged.

## Evidence

Source: D7 in the wave 1 and wave 2 reports.
