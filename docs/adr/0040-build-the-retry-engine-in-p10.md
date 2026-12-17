# 0040. Build ADR 0009's retry engine in the Turn-bounds ticket, and clear the Anthropic-stream ticket's error display without the 401 retries

- Status: accepted
- Date: 2026-12-09
- Decided by: under owner delegation, as an owner ruling
- Kind: delivery scope, like [ADR 0030](0030-close-p03s-m1-scope-in-the-default-renderer.md) and [ADR 0032](0032-close-p04s-m1-scope-in-the-default-renderer.md). It changes no product behavior, so it is neither parity nor a deliberate difference. Everything it moves stays required for M2 and for full parity.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D38 in the wave 8 report, finding 1.

[ADR 0009](0009-retry-only-before-response-content.md) makes Ryuzi's retries before response content parity: the comparator retries to the same destination with a byte-identical request, waits min(500·2^(n−1), 32000) ms plus 0–25%, makes up to 10 retries, and retries a 401 the same way. No ticket has built that retry engine.

- The Anthropic-stream ticket's wave 8 cycle (`p08/w8-p08-parity-interactive-no-content` at `9717927`, not integrated) recorded six clearances. Its fifth, E3 at 120x40 (reply rendering, three prompts, the thinking display and the 400 display), leaves out [the persistent 401](../../tests/fixtures/terminal/error-401-120x40.json) (evidence `b2536fc3-7e97-44eb-a910-b74caab29f98`). There the retry row runs to `attempt 10/10` before `Invalid API key · Fix external API key`, and Ryuzi has no engine to draw it: it shows a 401 at once as `∷ API Error: 401 <message>`. The Anthropic-stream ticket reported `blocked`, so no check ran on its cycle.
- [The invalid key in print mode](../../tests/fixtures/print/invalid-key-401.json) (`ef6cd06c-f10f-4ede-b5c8-e7202ae848f0`) and [529/500 before streaming](../../tests/fixtures/print/retry-before-stream.json) (`5788674f-5fec-4724-9528-e722033fbf10`) need the same engine. The print-result ticket names them for the Anthropic-stream ticket and the Turn-bounds ticket.
- The Turn-bounds ticket's interrupts during a retry wait need it too: [Esc during a retry wait](../../tests/fixtures/terminal/esc-during-retry-wait-120x40.json) (`d6407e41-aa8f-49d6-a3cf-2fe6d7abc973`), [the print interrupt during a retry wait](../../tests/fixtures/print/interrupt-during-retry-wait.json) (`87f6fad0-50d9-421f-a2ba-3e730f466a17`), [Esc during a 401 retry](../../tests/fixtures/terminal/esc-during-401-retry-120x40.json) (`c9c42bc0-e589-4151-bfc3-d0577c07a017`) and [Esc in the first and second 401 wait](../../tests/fixtures/terminal/esc-during-first-and-second-401-wait-120x40.json) (`694b91d0-ea05-43dc-811f-408890afe199`).

## Decision

**The Turn-bounds ticket builds the retry engine.** It covers which failures before response content are retried, the waits, the attempt limit, the retry rows and notices, the stream-json `system/api_retry` records, and the result after the last attempt. The Turn-bounds ticket clears it against `error-401-120x40.json`, `print/invalid-key-401.json` and `print/retry-before-stream.json`, and against the interrupts during a retry wait above.

**The Anthropic-stream ticket's entry 5 clears without the 401 display.** Entry 5 may clear its other rows as recorded. Its 401 display is the Turn-bounds ticket's, and stays required for M2 under the Turn-bounds ticket. The Anthropic-stream ticket builds no retry. Until the Turn-bounds ticket delivers the engine, a failure before response content ends the Turn at once, as the Anthropic-stream ticket's records describe.

Rationale: the Anthropic-stream ticket's entries (stream-json, the interactive reply display and ADR 0039's follow-up) do not depend on retries. Holding them back for the engine stopped the critical path in wave 8 and skipped seven implement nodes (finding 1). The Turn-bounds ticket bounds and interrupts a Turn, and a retry wait is a bound the user can interrupt: the interrupt fixtures above already need the engine. One ticket that builds both the waits and their interrupts keeps the two consistent.

## Options not chosen

None recorded.

## Consequences

- ADR 0009's rules are unchanged; only the ticket that delivers them moves.
- The turn-streaming characterization's other fixtures of retries before response content need the same engine, so they clear with the Turn-bounds ticket as well: 429 and the unified rate-limit headers, `retry-after`, `x-should-retry`, connection errors before a response, the retry notice on a terminal stderr, the interactive retry before streaming, and typing during a retry wait. No Anthropic-stream ticket clearance claims any of them.
- The delivery map's M2 needs the Turn-bounds ticket with the retry engine. The Anthropic-stream ticket and the Turn-bounds ticket record the move.
- The Anthropic-stream ticket's next cycle reports the 401 display as moved here, not as blocked. Its checks then run on its six entries (wave 8 report, frontier item 1).
- ADR 0009's Consequences point here.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
