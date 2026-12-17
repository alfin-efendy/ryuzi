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
- 2026-12-17, built: every ChatGPT subscription 200 and 429 that carries the default limit's levels (`x-codex-primary-*`, `x-codex-secondary-*`) is kept as the account's last seen reading in the per-account plan row, so a quota-aware Combo and the `/usage` panel have a level without a usage request; the default family is stored, not the family `x-codex-active-limit` names. A reading belongs to the account and credential revision that made the request; a window the reply did not carry stays; a row a redemption marked is left alone until the usage endpoint is read again; an account that answers is not exhausted, so a claimed exhaustion is dropped and a full window is not kept as current ([ADR 0060](../../../docs/adr/0060-show-subscription-quota-and-reset-credits-in-usage.md), amended 2026-12-17). Evidence: static reading of the first-party client's source, not measured; tests in `src/adapters/output/plan/tests.rs`, `src/adapters/output/openai/responses/tests.rs` and `tests/provider_accounts.rs`. Open: statuses other than 200 and 429 are not read; the other metered limit's family is not stored.
- 2026-12-17, built: a Claude subscription 429 carrying `anthropic-ratelimit-unified-representative-claim` or `anthropic-ratelimit-unified-overage-status` is the account's own limit and is not sent again; its `anthropic-ratelimit-unified-reset`, when ahead and at most eight days away, goes to a Combo's remembered limits. Every subscription reply carrying `anthropic-ratelimit-unified-status` gives the five-hour and seven-day windows (`-5h-` and `-7d-` `utilization` and `reset`), kept as the account's last seen reading through the same code and rules ([ADR 0062](../../../docs/adr/0062-pass-over-a-refused-account-and-remember-a-confirmed-limit-in-a-combo.md), amended 2026-12-17). Evidence: static reading of the comparator's code, not measured; tests in `src/adapters/output/anthropic.rs` and `src/adapters/output/plan/tests.rs`. Open: the comparator's enterprise exception, which needs the plan Ryuzi does not know; the grace, overage, slow and fallback headers; the plan name; the profile request.
- 2026-12-17, “Show usage as one compact block per Provider account” (owner decision, 2026-12-17). `/usage` opens the status panel's Usage tab. The separate panel is gone.
  The tab and `ryuzi usage` use `AccountUsage` and `render_account_usage` for `PROVIDER subscription · LABEL`, an optional plan and only real windows as `NAME · N% used` with a reset when known. `--json` is unchanged.
  Empty readings show `loading…`, `unavailable` or `usage unknown`. A failed read keeps saved figures under `Last usage (stale)` ([ADR 0060](../../../docs/adr/0060-show-subscription-quota-and-reset-credits-in-usage.md)).
