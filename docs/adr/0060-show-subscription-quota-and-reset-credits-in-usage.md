# 0060. Show subscription quota and reset credits in /usage and in one usage command

- Status: accepted
- Date: 2026-12-16 (date of the first commit)
- Decided by: the owner
- Kind: deliberate difference (an addition after the recorded text), decided by the owner on 2026-12-16.
- Deviates from reference: yes: the usage command, the Plan usage section and the root help rows are Ryuzi's own
- Spec: f04/R41; f04/R52; product-parity/D10
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Ryuzi signs in to subscriptions of several Providers and may hold more than one account for each. The comparator has one vendor and no recorded panel for a signed-in subscription, so nothing here is copied from it: the section, the command and their texts are Ryuzi's own.

Until now the quota of an account was read with `/quota PROVIDER LABEL` and `ryuzi auth quota`, and a Codex reset credit was redeemed with `/reset-credit` and `ryuzi auth reset-credit`. The owner decided on 2026-12-16 to put all of it in one place for each surface.

## Decision

In the shell, the `/usage` panel gains a section "Plan usage": one heading for each signed-in subscription account, a mark on the account in use, and its windows. Saved figures are shown at once; a fresh read runs off the drawing thread and may renew an expired grant, as the removed command did. A read that fails keeps the saved rows under "Last usage (stale)". The panel with no subscription account is unchanged.

A Codex account's reset credits are listed under its windows. Redeeming one cannot be undone, so it takes three steps in the panel: `r` opens the choices, Enter shows a question that names the account, and only a second Enter sends the request. Keys are ignored until the question has been drawn. Esc goes back one step and spends nothing. No second redeem starts while one is running, and the choices close when a redeem ends. Esc cannot recall a request already sent.

`/quota` and `/reset-credit` are no longer slash commands; typed, they get the answer of any unknown command.

On the command line, `ryuzi usage` prints every signed-in subscription account, `ryuzi usage PROVIDER --account LABEL` one account, and `--json` gives an array of objects with `provider`, `label`, `active` and `windows`, and nothing else about an account. `ryuzi usage reset-credit PROVIDER --account LABEL` lists the choices and spends nothing; `--confirm CHOICE` redeems one; `--open` opens the vendor's own page. `ryuzi auth quota` and `ryuzi auth reset-credit` are removed.

**Original root help decision (superseded by the amendment below).**

The root help prints the comparator's recorded help unchanged to its last line, then one blank line and a section of Ryuzi's own, `Ryuzi commands:`, with one row for `combo` (`List, set or delete Combos`) and one for `usage` (`Show the quota of the signed-in subscription accounts`), laid out by the recorded layout rule (same indent and description column as the recorded `Commands:` rows; a long description wraps as theirs do). No row is added to a recorded list: a row inside the recorded `Commands:` list shifted the screen rows the pseudo console replay compares, which is why the earlier attempt was taken out. The replays still compare against the recording `tests/fixtures/cli/root-help.json`: the text replay expects the recorded text followed by the section; the pseudo console replay moves each recorded screen row up by the section's height at that width and expects the section above the cursor row. A later command of Ryuzi's own is one more row of the section.

**Amended 2026-12-17 (one command list in root help).** The owner chose one list: Ryuzi's additions are not shown as a group of their own. The separate `Ryuzi commands:` section is gone. In `Commands:`, `combo` follows `auto-mode` and `usage` follows `update|upgrade`. Both rows follow the recorded layout rule.

To check the recorded command list at each recorded width, set aside exactly those two rows, including their wrapped lines, then compare the rest line for line with the comparator's recording. The replay enforces the same rule by inserting both rows into the expected text. Inserting a command can shift later rows on screen, which prompted the original decision. The terminal replay now compares the screen with the text of the rendered help, so those shifts no longer require a separate section.

Not done: a live redeem in a test. Every test of the redeem path runs against a scripted Provider.

**Amended 2026-12-16 (quota groups).** An Antigravity account's quota is read per quota group, and the saved reading keeps each group's session and weekly windows beside the account-wide ones, which stay the most constrained of all groups. A Model is matched to its group by the whole word of its family: the part of its identifier before the first hyphen, compared without case with each word of a group's name; when no group or more than one matches, the account-wide reading is used. A Combo target is given the reading of its Model's group, so a quota strategy passes over an account only when that group is spent.

**Amended 2026-12-17 (the last seen reading of a ChatGPT subscription).** A reply of the ChatGPT subscription path, a 200 and a 429, carries the levels of the account's default limit in headers, and Ryuzi keeps them as the account's last seen reading in the same per-account row the usage read writes, so that a quota-aware Combo has a level without a usage request and the `/usage` panel shows one at once, before its own read answers. The family stored is always the default one, `x-codex-primary-*` and `x-codex-secondary-*` (`used-percent` from 0 to 100, `window-minutes` from 1 minute to 31 days, `reset-at` from now to 31 days ahead), whatever family `x-codex-active-limit` names; the active family still names the limit in a refusal. A window outside those bounds, or with a reset outside them, is not kept. Rules:

- A reading belongs to the account identifier and the credential revision that made the request; without both, and on an API key's reply, nothing is written.
- A window the reply did not carry stays as saved.
- A row a redemption marked is left alone until the usage endpoint answers again; a failed read keeps the mark.
- An account that answers is not exhausted: a 200 drops a claimed exhaustion of the account, and a window at or above 100 percent, carried or saved, is cleared rather than kept as current. A 200 without a window changes a row only when the row claims exhaustion, and creates none.
- A reply with a window drops the row's stale mark and keeps a reset credit offer's own time.

**Amended 2026-12-17 (Show usage as one compact block per Provider account).** The separate usage panel and the mark on the active account's heading are superseded (owner decision, 2026-12-17). `/usage` opens the status panel on its Usage tab. Whether opened there or through `/status`, the tab and `ryuzi usage` use one type, `AccountUsage`, and one renderer, `render_account_usage`. The text shows one block per subscription account, with only the windows that have a percentage used. `--json` is unchanged.

- The heading is `PROVIDER subscription · LABEL`, with ` · PLAN` when known. Each window reads `NAME · N% used`, with ` · resets DATE` only for a known reset. The percentage is rounded to two decimal places without padding. Zero counts.
- Claude shows `MODEL weekly` before `5 hour` and `Weekly`. ChatGPT names each window by length (`Weekly`, `N day` or `N hour`), falling back to `Primary` or `Secondary`. Code review and other named limits prefix the length with the limit name and fall back to `NAME primary` or `NAME secondary`. Antigravity shows `GROUP 5 hour`, `GROUP weekly` and individual Model names. Account-wide minima stay in routing and JSON.
- With neither a visible window nor a credit balance, the row is `loading…` during a read, `unavailable` on failure or `usage unknown` after a read with no figures. With saved figures a failed read keeps them under `Last usage (stale)`. The same heading marks an old reading. Loading and failure clear the reset choices.
- When applicable the following rows are `Limit reached.`, `Reset credits available: N` for a positive count, `Credits: BALANCE` (a number, `unlimited` or `unknown`) and `Extra usage enabled.` Each reset choice reads `Codex rate limits (5 hour + weekly) · available · granted DATE · expires DATE`, with `unknown` for a missing date. The command prefixes it with `choice CHOICE ` and the tab with `N. `.

**Amended 2026-12-17 (whole percentages and group rows).** The Usage tab and the text form of `ryuzi usage` show whole percentages rounded down. For example, `99.9` reads as `99% used`. `--json` keeps the precision. For Antigravity the text shows only the Model groups with usage figures. An account with two such groups shows the five-hour and weekly windows of those two groups where known. Individual Model and per-feature rows are omitted.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: static reading of the first-party client's source, not measured; offline tests `codex_replies_feed_account_quota_and_combo` (`crates/ryuzi-engine/src/adapters/output/openai/responses/tests.rs`), `replies_keep_uncarried_windows_and_clear_a_claimed_exhaustion`, `an_answer_at_the_limit_is_not_an_exhaustion` and `redemption_in_flight_keeps_replies_out_until_usage_is_read_again` (`crates/ryuzi-engine/src/adapters/output/plan/tests.rs`), and `quota_is_scoped_to_saved_account_revision_and_model_and_drives_combo` (`apps/cli/tests/provider_accounts.rs`, where the headers on an API key's reply make no reading). Open: statuses other than 200 and 429 are not read; the other metered limit's family is not stored.

Evidence for the text and states is static reading, not measured.
