# P42: Inspect account, quota and organizational policy

ID: P42

Status: ready-for-agent

Milestone: M6

Families: F09, F14

Seams: S1, S4, S6

Requires gates: D0, M3

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per service operation, compare actual account-scoped response with unauthorized, unavailable or rate-limited states. A local preference cannot widen the service-side scope. The [Provider verification](../../provider-accounts/verification.md) records live quota reads for the enrolled subscriptions. Organization policy and the unauthorized, unavailable and rate-limited comparisons remain open.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C09](09-characterize-settings-and-policy.md), [C14](14-characterize-hosted-capabilities.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3; authorized service, scoped account and policy.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: this slice is in the first release for the quota of each Provider only; organizational policy is deferred. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
- 2026-12-16, built: the quota of each signed-in subscription account is shown in the `/usage` panel and by `ryuzi usage` (all accounts, one account, `--json`); a Codex reset credit is redeemed from the panel in three steps or with `ryuzi usage reset-credit … --confirm`. `/quota`, `/reset-credit`, `ryuzi auth quota` and `ryuzi auth reset-credit` are gone ([ADR 0060](../../../docs/adr/0060-show-subscription-quota-and-reset-credits-in-usage.md)). Organizational policy stays deferred. Not done: a live redeem in any test.
