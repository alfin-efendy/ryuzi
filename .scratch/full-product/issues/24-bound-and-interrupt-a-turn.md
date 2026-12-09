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
