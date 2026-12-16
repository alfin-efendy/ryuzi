---
title: "Provider accounts, Combos and remaining provider work"
spec_id: provider-accounts
status: approved
size: standard
created: 2026-12-12
approved: "2026-12-12 by alfin-efendy"
approved_digest: "sha256:4cee80ff60105d3c192084e48fc2940bc4688de38b769dd8728caf17891a05e0"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# Provider accounts and Combos

## Summary

Developers can keep work and personal access to one Provider separate. A Combo names an ordered set of destinations for a Turn. This extends the [provider handover](../full-product/provider-handover.md) across P06–P12, including Turn control, Antigravity and OpenCode Free.

## Intent and success

> kerjakan seluruh task provider yang masih belum selesai dan enhance agar bisa multiple account
>
> tambahkan feature combo saja

- **SC1** Save two accounts, restart, route to each, disconnect one and use the other. Verify recipients and absence of secrets in output and journals.
- **SC2** Observe the exact Combo attempt order on scripted failure, cancellation and success. Zero requests reach a destination denied history access.
- **SC3** Each P06–P12 delivery item has evidence or a named blocker. P11 requires three live prompts. Each eligible P12 method requires a real sign-in and reply.

- **SC4** Verify all six Combo strategies with fixed time, quota snapshots, in-flight counts and deterministic draws.
- **SC5** Canceling a setup or reset leaves saved access and credits unchanged. A confirmed Codex redemption spends at most one credit.

## Goals, non-goals, anti-goals

Keep one executable. Keep login independent of Model selection. Prevent accidental billing, duplicated Actions and disclosure of history to another account.

## Requirements

- **R1** Finish P06 record corrections D52 and P07 access cases D45–46. Preserve ADR 0035 logout behavior for one account. Approve interactive environment keys separately for Anthropic and OpenAI. Read saved credentials only when access changes or a request needs one.
- **R2** Add named API key and subscription accounts. Print falls back to the saved default when the environment key is absent. Preserve project then process precedence for environment keys. Never send saved credentials to an endpoint set by an untrusted Workspace.
- **R3** Add verified HTTPS using Windows trust roots, HTTP_PROXY, HTTPS_PROXY and NO_PROXY. Retain loopback HTTP. Reject redirects. Extend P09 with system context, tools, tool history, streamed tool arguments, reasoning, usage, stop reasons, stream-json, errors, request IDs and ADR 0039 empty replies.
- **R4** Finish P08 and P10. Apply ADR 0009 retries to every native adapter. Handle Winsock 10106 without SystemRoot immediately. Cover cancellation during retry, after content and on a second request. Queue prompts and defer login, logout and account changes until the Turn ends.
- **R5** Implement --effort, --fallback-model, --max-budget-usd, --max-turns and --betas against fixtures/print and ADR 0034. Resolve Models through ADR 0036. Populate /model, defaults and Session-only effort from Provider listings or settings. Reject unsupported options before sending. Preserve bare Anthropic IDs until another catalog resolves them unambiguously.
- **R6** Complete P11 on local Ollama. For P12 implement native Claude and ChatGPT/Codex OAuth with their respective backend protocols where authorized. Support challenge cancellation, expiry, refresh, status, local removal and separate reporting of remote revocation. Apply ADR 0014's optional Claude warning at login and once per Session. ChatGPT has no such warning.
- **R7** Provide antigravity via native OAuth only. Require a client registered for Ryuzi and permission to use the inference service. Report unavailable before login if either is missing. A successful Google identity check alone cannot enable dispatch.
- **R8** Offer opencode-free through Zen at https://opencode.ai/zen/v1 under ADRs 0014 and 0017. List only explicitly free Models. Match the declared Messages, Responses or Chat Completions protocol. Exclude unknown pricing or protocol. Show refusals including FreeUsageLimitError. Never add an implicit billed destination.
- **R9** Select a Combo in either mode. Use only its named targets, recheck access before dispatch and record actual Model usage. Treat a different account as a new recipient for consent.

- **R10** Mirror the older Ryuzi account workflow in CLI and TUI. Include setup, sign-in, rename, ordering, connection and Model tests, quota refresh and confirmed Codex credit redemption.
- **R11** Use 9router's separate protocol executors. At setup and first use per Session, show a nonblocking warning on affected routes about account restrictions, possible extra charges and service refusal. Keep Claude's ADR 0014 setting. Show billing changes for explicitly configured mixed Combos. Warnings go to stderr in print mode. Keep machine output clean.
- **R12** Support exactly the six strategies below for this release. Let users choose a strategy per Combo and edit its targets and weights.

## Current state

At 6f2be27, src/application/chat.rs keys CredentialStore by Provider. src/adapters/output/credentials.rs protects one key per Provider. src/adapters/output/http.rs accepts plain HTTP. The [handover](../full-product/provider-handover.md) inventories the remaining checks. P06 already passes offline routing.

## Constraints

Use Ryuzi's own identity. Keep credentials out of settings, argv, history, fixtures and diagnostics. Preserve the single binary and the adapter boundary. Owner clearance and integration remain separate per [tracker rules](../../docs/agents/issue-tracker.md).

## Approaches considered

A manual switch alone keeps routing simple but cannot express a backup destination. Explicit Combos keep the allowed recipients reviewable. Quota ranking uses per-account snapshots when available and an explicit missing-data policy. A desktop companion would duplicate the terminal workflow.

## Design

### Terminal workflow

> [ADR 0061](../../docs/adr/0061-open-provider-access-and-model-selection-from-two-commands.md) supersedes the terminal workflow and command mappings below (original lines 73–96). The approved snapshot remains here for reference.

Use the existing terminal menus and masked credential input. Arrow keys move, Enter selects and Esc cancels. Discard late results after cancellation. Never place secrets in the composer.

| CLI | TUI | Behavior |
| --- | --- | --- |
| ryuzi auth setup | /login | Choose Provider, sign-in method and account label. Offer browser, device code, masked key or keyless use according to capabilities. Reuse completed settings. Show connected accounts and Add account on repeat visits. |
| ryuzi auth accounts P | /account P | Show order, default, method and health. Offer select, rename, move up/down, test and confirmed deletion. Show accounts in this order in the picker and Combo editor. Moving rows leaves the default and explicit Combo order unchanged. |
| ryuzi auth test P --account A | Account → Test | Show success or a redacted failure for A. |
| ryuzi auth models P --refresh | /model → Refresh models | Preserve successes and report failures per account. Offer Test model and Test all with progress and cancellation. |
| ryuzi auth models P --test MODEL or --test-all | /model → Test | Identify the destination and warn about possible charges. Use a fixed minimal prompt with no history, Workspace context or tools. |
| ryuzi auth quota P --account A | /quota P A | Fetch quota for A. Offer Refresh and Retry. |
| ryuzi auth reset-credit openai --account A | /quota → Reset credit | Ask “Spend one reset credit for A?” Default to Cancel. Never redeem in headless mode. |
| ryuzi combo | /combo | List, create, edit or delete user Combos. Select strategy, add ordered targets, edit weights, review destinations and billing, then save atomically. |

Show plan, warnings, used and remaining percentages, reset time in local time and remaining credit count when supplied. Preserve the last snapshot with a stale label on failure. Missing data means unknown. Only attach responses to the requesting account revision. Begin with OAuth Claude and Codex quota support where available. Other accounts show unsupported until their adapter supplies data.

Only offer redemption when the connected Codex account supports it and has a credit. Lock the action while pending. Use one operation ID per confirmation. Reload quota after success. On uncertain completion reconcile before another attempt. Never purchase a reset, spend automatically or clear a Provider's limit locally.

### API contract

| Operation | Result |
| --- | --- |
| ryuzi auth login P --account A --method M | Prompt for a key or start OAuth. First saved account becomes default. Require --replace for an existing name. |
| ryuzi auth use P A | Set the saved default for future launches. |
| /account P A | Select for this Session only. |
| ryuzi auth status | List Provider, label, method, source, default and availability. Preserve the single-account output. |
| ryuzi auth logout P --account A or /logout P A | Remove only A. Leave the default unset if A was default. |
| /model combo::NAME or --model combo::NAME | Resolve a user-defined Combo. Reject simultaneous --fallback-model or --account. |
| --account A | Pin one saved account for the selected Provider. |

Explicit selection wins over environment and default. Missing explicit accounts fail. Bare logout targets the account used by the Active Model. With multiple candidates and no selection, list choices and remove nothing. Use ADR 0035 for Provider selection.

### Data model

```mermaid
erDiagram
    PROVIDER ||--o{ ACCOUNT : owns
    COMBO ||--|{ TARGET : orders
    PROVIDER ||--o{ TARGET : serves
    ACCOUNT o|--o{ TARGET : pins
```

| Record | Fields and lookup |
| --- | --- |
| Provider | id, optional defaultAccount ID |
| Account | Unique (provider, label), stable account ID, display order, credential revision, method api_key or oauth, DPAPI blob bound to Provider ID and account ID |
| Combo | Unique name, strategy, nonempty ordered targets in user settings only |
| Target | provider, model, stable account ID and optional positive integer weight (default 1). Omit account only for keyless access. |

Read legacy entries as default using the old protection scope. On the first mutation re-protect under the new scope and atomically replace credentials.json under a writer lock. Preserve the original on failure. Commands accept labels. The Combo editor saves stable IDs and displays current labels. Rename only changes the label. Reusing a deleted label creates a new ID. Deletion leaves affected Combos visibly unresolved until edited.

### Modules and interfaces

Resolve account and Combo choices in application code. Keep transport, OAuth, storage and protocol translation in output adapters. Keep command parsing and rendering in input adapters. Coordinate Provider, Request or Delta changes with parallel work.

### User-defined Combos

Create, edit or delete entries in settings.json in the global data directory (ADR 0004). Reload on launch. Example with invented Model IDs below.

```json
{
  "combos": {
    "work": {
      "strategy": "priority",
      "targets": [
        {"provider":"openai","account":"acct-01","model":"example-a"},
        {"provider":"openai","account":"acct-02","model":"example-a"},
        {"provider":"anthropic","account":"acct-03","model":"example-b"}
      ]
    }
  }
}
```

Use the OmniRoute strategy registry at 27d9b3e2eb as the behavioral reference. Preserve the chosen strategy across restarts. Resolve explicit targets before selecting an executor.

| Strategy | First target and retry order |
| --- | --- |
| priority | Use declared order. |
| weighted | Draw proportionally to configured weights without replacement. |
| round-robin | Advance the Session cursor once per dispatched Turn, then wrap in list order. Start at zero in a new process. |
| reset-aware | Rank by remaining quota and reset proximity using scoreResetAwareQuota in quotaScoring.ts. Rotate the leading tie band. |
| quota-share | Deprioritize saturated windows. Accumulate weighted deficits and prefer the less busy of the leading two candidates. Reset the winner's deficit. |
| quota-weighted | Draw from positive reset-aware scores divided by one plus active request count. Remove each attempted target from this draw. |

For quota strategies use fresh eligible accounts first. Unknown or stale snapshots come last in declared order. If all are unknown, use priority and explain why. Skip confirmed exhaustion until the reset or a fresh positive reading. Reserve the selected slot before dispatch and release it on success, failure or cancellation. Never treat an unavailable quota check as a zero balance.

After bounded retries, move on only for a pre-stream 429 or 5xx response. Stop on authentication errors and explicit service restrictions. Each target gets one bounded attempt sequence per Turn. Keep the first responding target for tool follow-ups. Count all attempts against the same budget. On exhaustion report attempted labels and final error without secrets.

> Exception, 2026-12-17 ([ADR 0062](../../docs/adr/0062-pass-over-a-refused-account-and-remember-a-confirmed-limit-in-a-combo.md)): in a Combo that carries `continueTurn`, a tool follow-up that fails before content with a 429 or 5xx, or a proven refusal of the account, moves to the Combo's next target. The approved snapshot above and its example remain unchanged; [ticket 01](issues/01-terminal-accounts-and-combos.md) records the member.

## Behaviour, edge cases and errors

Bind consent to Provider, endpoint and credential revision. Replace or recreate an account with a fresh revision. Preserve revision on same-identity refresh. A Combo or environment-only selection cannot identify a saved logout target. Require an explicit account before removing saved access in those cases.

Allow mixed billing in an explicit Combo. Warn before a chargeable destination is used. A standalone free route never selects a paid account.

Reject duplicate targets, nested Combos and unknown names. Never silently replace a deleted account. Before sending existing history to a new recipient, ask in the terminal. Refusal or headless transfer stops before dispatch per ADR 0010. Stop on cancellation, partial output, tool activity or an uncertain delivery. No replay after a stream starts.

## Testing decisions

Reproduce retry and interrupt defects on loopback first. Compare recipients, request bodies, stream events and counts before and after. Exercise DPAPI failures, null buffers, legacy migration, concurrent writers, environment precedence, expiry and logout isolation. Run cargo fmt --check, cargo clippy --all-targets --locked -- -D warnings and cargo test --locked with an isolated RYUZI_TEST_ROOT. Run ignored terminal suites serially.

For P06–P09 check both Providers in the binary, missing keys in JSON and stream-json, Session-only relaunch, Ultracode eligibility under D46, and terminal payload, Markdown and usage differences. Compare each unresolved case with its ticket before closing it.

For P11 observe two Messages prompts then one Chat Completions prompt after consent on ryuzi-ollama with qwen3:0.6b. Test refusal separately. For P12 reserve live checks for the orchestrator with authorized accounts. Record blocked checks separately.

Use fake quota and redemption adapters for tests. Cover stale responses after rename or replacement, unknown windows, two simultaneous clicks, cancellation and uncertain completion. Exercise all six strategies on the same candidate set, including exhausted accounts and zero available targets. Verify reset and billing warnings on both terminal paths without spending real credits.

## Rollout

Land transport and adapter checks first, then account migration and selection, OAuth and catalogs, then Combo routing and live proof. Before rollback restore the protected pre-migration file from a user backup. Earlier builds cannot read named accounts.

## Decision log

| ID | Decision | Decided by |
| --- | --- | --- |
| D1 | Complete the handover and add named accounts and Combos. | user |
| D2 | Print uses the saved default when no environment key exists. | user |
| D3 | Use native OAuth for Antigravity. | user |
| D4 | Scope consent to each recipient account. | agent's call |
| D5 | Use the proposed command grammar, migration and default rules. | agent's call |
| D6 | Follow the handover recommendations for D45, D46 and D49–D52. Measure unresolved D50 cases and hosted reasoning support before changing their contracts. | agent's call |
| D7 | Each user-created Combo controls its strategy. | user |
| D8 | Use Session-local rotation and bounded attempts. | agent's call |
| D9 | Invalidate consent on replacement. | agent's call |
| D10 | Work in a separate Git worktree. | user |
| D11 | Follow 9router provider behavior with nonblocking warnings and allow explicitly mixed Combos. | user |
| D12 | Use OmniRoute priority, weighted, round-robin, reset-aware, quota-share and quota-weighted. | user |
| D13 | Bring the older Ryuzi setup, order, tests, quota and Codex reset confirmation to CLI and TUI only. | user |
| D14 | Group setup with the existing auth commands. Treat unsupported quota as unknown. | agent's call |

## Left to the builder

Choose a TLS crate in an ADR and split implementation by the existing ticket checks.

## Out of scope

External routers, vendor CLI processes, importing another client's tokens, nested Combos and quota prediction.

## Open questions

- **Q1** Can Ryuzi obtain an authorized Antigravity client and inference grant? Spike: blocks R7.
- **Q2** Which subscription methods have authorized client registrations and test accounts? Spike: blocks R6.
- **Q3** Which authorized interfaces expose per-account quota and Codex credit redemption to Ryuzi? Spike: blocks R10.

## Links

- [Provider work and open decisions](../../plans/README.md)
- [Local tracker](../../plans/ticket-breakdown.md)
- [Google Antigravity access rules](https://antigravity.google/docs/faq/)
- [OpenCode Zen](https://opencode.ai/docs/zen)
- Reference designs include 9router open-sse/services/combo.js, OmniRoute open-sse/services/combo/applyStrategyOrdering.ts and ryuzi_fail PROVIDERS.md and crates/api/src/provider_http.rs.
- [Dispatch paths and verification across three reference projects](research/provider-paths.md)
- [Older Ryuzi terminal and Cockpit workflows](research/legacy-ux.md)
