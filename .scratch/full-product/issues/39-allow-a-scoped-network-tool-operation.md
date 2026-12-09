# P25: Allow a scoped network tool operation

ID: P25

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] A fixture receiver sees only the authorized request. A denied or changed destination receives nothing; a timeout is not success.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md); controlled endpoint.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0042](../../../docs/adr/0042-fetch-without-the-hosted-domain-check.md) (D40) fixes WebFetch. Ryuzi makes no domain-check request, fetches as `ryuzi/<version>`, and summarizes with the helper Model, else the active Model. The comparator's output with `skipWebFetchPreflight` is the comparison. Which Providers serve WebSearch is not decided.
