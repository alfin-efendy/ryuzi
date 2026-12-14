# P53: Discover deferred tools with ToolSearch

ID: P53

Status: needs-triage

Milestone: M4

Families: F05, F08, F09

Seams: S1, S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [P20](34-approve-or-deny-a-particular-action.md) and accepted comparator contracts for each mode under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

Discover the tools available to the current Session while keeping discovery separate from permission to run a call.

- [ ] Compare the initial tool inventory, deferred names, keyword searches and select: lookups. Include a limit, ties, multiple names, duplicates, unknown names and no matches.
- [ ] Inspect the correlated search result and the next request for the exact tool references and schemas. Compare direct calls before discovery with calls after discovery, including WebFetch when P25 is present.
- [ ] Change policy or remove a contribution. An unavailable or stale result must not grant an Action. A peer inventory change also requires P31 and C11 evidence.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). Compare at the [approved seams](../spec.md#testing-decisions-acceptance-seams) and record remaining gaps in the [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-13. Initial scope from the rewrite request and a static reading of the 2.1.337 reference. Verify the tool surface, inputs and negative paths with project-owned fixtures before clearance.
- 2026-12-14. A live test by the owner showed that the tools built as deferred (NotebookEdit, WebFetch, WebSearch) never reached a Model, since nothing loads a deferred tool before this ticket is delivered. Until then the three are offered directly ([ADR 0056](../../../docs/adr/0056-offer-deferred-tools-directly-until-tool-search-exists.md)). Delivering this ticket puts the deferral back in the same change and adds a check that a request from a real launch path offers or announces every tool a Model may call. The owner asked for this ticket to come next.
