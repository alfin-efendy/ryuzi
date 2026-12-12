# Provider setup and quota in the older Ryuzi

This is the reference Ryuzi at aa26beb. It is separate from the incomplete ryuzi_fail checkout. All paths below are relative to the reference repository.

| User action | Observed behavior | Source |
| --- | --- | --- |
| Run setup | Prompt for missing required settings. Repeating setup with complete settings succeeds without asking again. | `crates/control/src/setup_cmd.rs` lines 15–60 and 104–144 |
| Add account | Choose sign-in method, enter a label and use browser OAuth, a device code or a masked API key. Dismissing the form cancels pending work. | `apps/cockpit/src/components/connections/ConnectionMethodForm.tsx` lines 330–488 and `apps/cockpit/src/components/modals/AddConnectionModal.tsx` lines 7–25 |
| Manage accounts | Move an account up or down, test it, rename it or confirm removal. Refresh model lists per Provider, test a Model or test all with progress and per-account errors. | `apps/cockpit/src/views/ProviderDetailView.tsx` lines 148–227, 305–415 and 550–647 |
| Inspect quota | Claude and Codex OAuth accounts expose plan, message, limit status, named windows of usage, remaining percentages and reset times. No quota capability for API keys. | `crates/core/src/llm_router/quota.rs` lines 24–63 and `apps/cockpit/src/components/AccountQuotaSummary.tsx` lines 65–114 |
| Refresh quota | Keep the previous result during refresh. Mark failures and offer retry. Ignore a late reply for a previous account. | `apps/cockpit/src/hooks/useConnectionQuota.ts` lines 35–85 |
| Spend a reset credit | Show the Codex balance. Ask before spending one credit on the named account. Prevent duplicate submissions and refresh after success. | `apps/cockpit/src/components/modals/ConfirmAccountActionModal.tsx` lines 35–53, `apps/cockpit/src/hooks/useConnectionQuota.ts` lines 87–108 and `crates/core/src/llm_router/quota.rs` lines 675–699 |

A scheduled reset, a quota refresh and a credit redemption have different effects. The reference can redeem an existing credit. A [paid weekly reset](https://help.openai.com/en/articles/20001507-paid-weekly-work-and-codex-rate-limit-resets) is a separate purchase. Neither operation should run as part of automatic routing. No live credit was spent in this review.

## Combo behavior in OmniRoute

At 27d9b3e2eb, `open-sse/services/combo/strategyRegistry.ts` lines 119–208 define 23 strategies. The registry distinguishes ordering, session affinity, concurrency reservations and multi-request execution. `roundRobinCombo.ts` lines 211–270 cover queue, retry and eligibility checks. `quotaStrategies.ts` lines 1–23 describe shared per-connection snapshots and tie rotation. Keep quota snapshots scoped to account identity when sharing them between a status display and the resolver.
