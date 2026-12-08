# P10: Bound and interrupt a Turn

ID: P10

Status: ready-for-agent

Milestone: M2

Families: F05

Seams: S2, S3

Requires gates: D0, M1

Predecessors: P06

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per option, exercise budget, effort, usage, interruption, suggestions or supported fallback. Compare requests with suggestions on/off; the first-transfer restriction still holds. No silent retry, reroute or unsupported option reported as applied. An explicit `--fallback-model` and the per-model effort cap apply in print text mode without a notice, as in the comparator, and the JSON result's `modelUsage` names the Model used ([ADR 0034](../../../docs/adr/0034-apply-fallback-model-and-effort-cap-without-a-notice.md), D31).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md); first-dispatch decision for transport-failure cases.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
