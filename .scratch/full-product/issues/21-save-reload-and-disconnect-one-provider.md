# P07: Save, reload and disconnect one Provider

ID: P07

Status: ready-for-agent

Milestone: M2

Families: F04

Seams: S3, S6

Requires gates: D0, M1

Predecessors: P06

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] With a test secret in a disposable Windows profile, restart and inspect access status. DPAPI failure is an error; environment-only credentials are never saved. Removing one Provider leaves the other untouched.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C04](04-characterize-provider-access-and-selection.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md); source-precedence decision for the mixed-source case.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
