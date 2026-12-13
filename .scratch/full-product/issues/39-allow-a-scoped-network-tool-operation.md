# P25: Allow a scoped network tool operation

ID: P25

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: recorded

Integrated: pending

Blocked by: Open entries beyond the [scoped print WebFetch contract](../clearances/P25.json). [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md) satisfies milestone entry. [P20](34-approve-or-deny-a-particular-action.md) is integrated on the implementation base. [ADR 0042](../../../docs/adr/0042-fetch-without-the-hosted-domain-check.md) accepts the scoped WebFetch contract.

## Delivery

- [x] A fixture receiver sees only the authorized request. A denied or changed destination receives nothing and an incomplete response exceeding its deadline is an error.
- [x] Compare the recorded print WebFetch entry and its negative paths at [S1 and S4](../spec.md#testing-decisions-acceptance-seams). The [paired report](../waves/p25-webfetch-differential.md) records remaining differences and unverified conditions.

Contract tracks: [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md); controlled endpoint.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0042](../../../docs/adr/0042-fetch-without-the-hosted-domain-check.md) (D40) fixes WebFetch. Ryuzi makes no domain-check request, fetches as `ryuzi/<version>`, and summarizes with the helper Model, else the active Model. The comparator's output with `skipWebFetchPreflight` is the comparison. Which Providers serve WebSearch is not decided.
- 2026-12-13, implementation checks on the P25 branch. The executable suite records the HTTP-to-TLS upgrade, headers, helper request, cache reuse, a denied rule, a same-origin redirect that ends at a different port, timeout, binary bytes saved under the Session and an oversized body. The changed port received no connection and the incomplete response sent no helper request. The fixture expectations informed these checks. A fresh paired comparator run and the other conditions in the [clearance](../clearances/P25.json) remain unverified.

- Review follow-up on 2026-12-13. The [executable checks](../../../tests/tool_loop.rs) exercise a qualified Anthropic helper selector, a compressed page with the advertised compress encoding, independent deadlines and idle limits, and transient binary results. The [recorded entry](../clearances/P25.json) covers the print contract of ADR 0042 only. The interactive path is present on this branch. Its approval, cancellation and transcript comparison remain pending separately. The cache is invalidated on a change of Session result folder.

- 2026-12-13, [paired WebFetch comparison](../waves/p25-webfetch-differential.md). Evidence `71bf1736-a17a-4074-ac77-9b84b8c84194` records 25 print case pairs. The unauthorized requests and redirect destinations were untouched, and expired deadlines sent no helper request. Evidence `33161f9c-dcd4-4b4a-8e6c-64827a7f2e42` records the six interactive approval and receipt cases for separate review.
