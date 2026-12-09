# P10: Bound and interrupt a Turn

ID: P10

Status: ready-for-agent

Milestone: M2

Families: F05

Seams: S2, S3

Requires gates: D0, M1

Predecessors: P06

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 9's clearances cover, entry by entry, print mode's retry engine ([P10.json](../clearances/P10.json)), the after-status-line cut ([P10-after-status-line-cut.json](../clearances/P10-after-status-line-cut.json)), the retry row at 120x40 ([P10-retry-row-120x40.json](../clearances/P10-retry-row-120x40.json)) and the interrupts during a retry wait ([P10-retry-wait-interrupts.json](../clearances/P10-retry-wait-interrupts.json)); every other part of this ticket stays pending until a clearance names it.

## Delivery

- [ ] Per option, exercise budget, effort, usage, interruption, suggestions or supported fallback. Compare requests with suggestions on/off; the first-transfer restriction still holds. No silent retry, reroute or unsupported option reported as applied. An explicit `--fallback-model` and the per-model effort cap apply in print text mode without a notice, as in the comparator, and the JSON result's `modelUsage` names the Model used ([ADR 0034](../../../docs/adr/0034-apply-fallback-model-and-effort-cap-without-a-notice.md), D31).
- [ ] Build [ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md)'s retry engine for failures before response content ([ADR 0040](../../../docs/adr/0040-build-the-retry-engine-in-p10.md), D38): which failures are retried, the waits, the attempt limit, the retry rows and notices, stream-json `system/api_retry`, the result after the last attempt, and interrupts during a wait. Every retry goes to the same destination. Clear it against `terminal/error-401-120x40`, `print/invalid-key-401`, `print/retry-before-stream` and the interrupts during a retry wait (interactive, print, a 401 retry, and the first and second 401 wait).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md); first-dispatch decision for transport-failure cases.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0040](../../../docs/adr/0040-build-the-retry-engine-in-p10.md) (D38) adds ADR 0009's retry engine to this ticket (Delivery above). Its fixtures are [the persistent 401](../../../fixtures/terminal/error-401-120x40.json), [the invalid key in print mode](../../../fixtures/print/invalid-key-401.json), [529/500 before streaming](../../../fixtures/print/retry-before-stream.json) and the interrupts during a retry wait, with C05's other fixtures of retries before response content.
- 2026-12-09, wave 9 implement cycle on `p10/w9-p10-retry-engine-and-interrupts`, built on `p08/w9-p08-merge-main-and-verify` (`e92eb24`, which carries `main` at `c6633a9`; P08's integration is still pending with the owner). Four clearances recorded under owner delegation: [P10.json](../clearances/P10.json) (print mode's retry engine), [P10-after-status-line-cut.json](../clearances/P10-after-status-line-cut.json), [P10-retry-row-120x40.json](../clearances/P10-retry-row-120x40.json) and [P10-retry-wait-interrupts.json](../clearances/P10-retry-wait-interrupts.json). Tests first at `0ecbac8` and `f23f6b3`; code at `2189bef` (the engine and print mode) and `4531ea7` (the shell's retry row, Esc before content, print mode's Ctrl+C and Ctrl+Break). The node's own differential against the pinned comparator, evidence `da260bbf-862c-42a2-aef9-11670da3e0ce`: batch 1 (Ryuzi at `2189bef`) ten print cases — 529 twice in text and stream-json, one 401, `retry-after: 61` on a 429, `x-should-retry: false` on a 500, two closes before the status line, a reset right after it, three 529s, `retry-after: 2` on a 429 and the unified rate-limit headers — matched on exit status, stderr, stdout or the records' kinds and retry fields, the number of main-model requests and their identity; batch 2 (Ryuzi at `4531ea7`) four console interrupts — Ctrl+C before the first event in stream-json and text, Ctrl+C in the second wait after a 529, Ctrl+Break before the first event — matched the same way, and again with Ryuzi at `3705418` (evidence `daa7155b-82f0-43c4-bbe3-ec07d9958cfb`). The comparator's pin was checked before the first probe and after the last; the SSH stub logged nothing, and no Credential Manager target was added or removed. Interactive cases were compared on the shell's TestBackend frame only; no pseudo-console differential was run (clearances, unverified items). Not delivered in this cycle, so not cleared: interrupts during a stream (the aborted partial records in print, `∷ Interrupted · …` and the next request's history interactively, with P08's 'cancel a second request' box), queued prompts during a Turn and `/login` and `/logout` held until it ends, ADR 0034's `--fallback-model`, `--effort`, `--max-budget-usd` and `--max-turns` (the budget also waits on a decision on Ryuzi's cost basis, `unknown` under ADR 0020, which ADR 0034's Consequences leave open; the per-model effort cap needs the Provider's listing, which the Anthropic adapter does not read under ADR 0021; the tool cases need P20). Open point for the Decide phase: P10.json applies the repeated-529 limit to every Model, where by static reading the comparator applies it to an API key only for its opus, fable and mythos families or with `--fallback-model`; a family table would be a built-in catalog (ADR 0001). Queued for C05 as Measurement items in the same commit.
