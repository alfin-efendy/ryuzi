---
id: engine-session-and-turn/40
type: task
title: "The Turn driver enforces the budget and the turn limit"
status: done
blocked_by: [39]
covers: [R12, SC1, SC4, R21]
areas: [engine/turn-driver]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The Turn driver enforces the budget and the turn limit

## Outcome

A Turn submitted through the handle can carry a budget in US dollars and a turn limit. The driver prices each reply with print mode's pricing and ends the Turn when either limit is reached, with the result print mode reports today. The budget meters every request the Turn sends, as print mode's `Configured::send` does: the conversation, the sub-agent (`Isolated`) requests, whose background runs count apart from the Turn, and the WebFetch helper requests. 38 moved the routing of those three kinds of request into the driver; this ticket adds the metering to it. The pricing moves from print mode into the engine, and print mode reads it from there. The shell passes neither option. Print mode still runs its own loop until 42, so both clients behave as before.

## Why

The first expand step of R12 for print mode's needs (D12). Spec: engine-session-and-turn R12, SC1, SC4, R21; D12, D19.

## Interfaces

Consumes (exists at this ticket's base):
- The Session handle: submit a prompt with the Turn's pinned `Outgoing`; read the events from one channel (from 39)
- The engine Turn routes conversation, sub-agent (`Isolated`) and WebFetch requests, as the shell routes them today. 40 adds the budget to that routing. (from 38)
Produces (exact, because 42 builds on it):
- Turn options given at submit: a budget in US dollars and a turn limit, both optional. When either is reached, the driver ends the Turn with the result print mode reports today. The usage of each round and the stop reason come with the Turn's result.
- The budget meters the conversation, the sub-agent and the WebFetch helper requests of the Turn. A recipient is metered as print mode meters it today: a Combo always, and any other recipient except `opencode-free`. The usage of background sub-agents comes with the Turn's result apart from the Turn's own usage.
- The pricing that print mode's `Spending` holds today lives in the engine: the `Usd` type, the price of a usage for a Provider and Model, and the running total. The user's `modelPricing` table reaches the Session as a value that print mode sets, read from the user's settings file by an adapter, as `Spending::load` reads it today, because `crates/ryuzi-engine/src/application/` reads no file (ADR 0074).
- The driver keeps one running cost total for the Session. It adds every priced reply of every Turn, with or without a budget, so that a later Turn's budget check includes the earlier Turns, as print mode's one `Spending` does across the prompts of a run.
- Two read-only engine accessors: the Session's running total in US dollars, and the cost of a usage for a Provider and Model. Print mode's `Records` read them for `total_cost_usd` and for the `costUSD` of each Model in `modelUsage`.
- One engine function checks the pricing before dispatch, from the budget, the recipient's key source, the Model, the fallback Model and the Combo's targets. It returns `Cannot enforce --max-budget-usd without verified model pricing. No request was sent.` when a priced Model is missing, as `Spending::load` does today. Print mode calls it where it calls `Spending::load`.
- Each request of a Turn with a budget carries the budget reminder, `USD budget: $<total>/$<limit>; $<remaining> remaining`, which replaces the previous round's reminder, as `Spending::reminder` does today.

## Acceptance criteria

- [ ] AC1 Given a Turn with a budget below the cost of its first reply, when the reply arrives, then the driver ends the Turn with the budget result and the cost that print mode reports today for the same reply. Verify: a new unit test at the handle, with the values of print mode's existing budget test.
- [ ] AC2 Given a turn limit of 1 and a reply that holds a tool call, when the driver runs the Turn, then it ends the Turn after one round with print mode's turn-limit result. Verify: a new unit test at the handle.
- [ ] AC3 Given a Turn with a budget and a foreground sub-agent call whose reply costs more than the budget left, when the sub-agent's reply arrives, then the driver charges it to the budget and ends the Turn with `Error: Exceeded USD budget (<limit>)`, as print mode does. Verify: a new unit test at the handle. Print mode has no integration test of this case at local main, so the test first pins print mode's result at this ticket's base and then checks the driver against the same values.
- [ ] AC4 Given a Turn with a budget and a WebFetch call whose helper reply costs more than the budget left, when the helper's reply arrives, then the driver charges it and ends the Turn with `Error: Exceeded USD budget (<limit>)`. Given a helper Model without verified pricing, the call fails with `Cannot enforce --max-budget-usd without verified helper Model pricing.` Verify: a new unit test at the handle, one case each, pinned first against print mode's result at this ticket's base, as in AC3.
- [ ] AC5 Given a Turn with a budget on a metered recipient, when the conversation's request or a sub-agent's request makes an automatic follow-up without usage, then the driver interrupts it and the Turn fails with `Cannot enforce --max-budget-usd before an automatic follow-up without usage.`. A sub-agent's follow-up on `opencode-free` outside a Combo is not refused, as today. Verify: a new unit test at the handle, one case each. The conversation case uses the values of `print_budget_refuses_an_automatic_follow_up_without_a_usage_checkpoint` in `apps/cli/tests/print.rs`; the sub-agent cases are pinned first against print mode at this ticket's base, as in AC3.
- [ ] AC6 Given a Turn that launches a sub-agent in the background, when the sub-agent's run spends tokens, then they come with the Turn's result apart from the Turn's own usage, with the figures print mode reports today. Verify: a new unit test at the handle, with the values of `a_background_sub_agent_is_told_with_the_comparators_records_in_their_order` in `apps/cli/tests/print/agents.rs` (24 input tokens in the Turn's usage, 48 in the run's). The recording `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` holds only the sub-agent's 17 tokens and does not compare usage.
- [ ] AC7 Given the code after this ticket, then print mode's own pricing module no longer exists (the pricing lives in `crates/ryuzi-engine/src/application/pricing.rs`), and print mode reads the pricing, the total and the cost of a usage from the engine. Verify: the file is gone; `apps/cli/tests/print.rs` passes unchanged.
- [ ] AC8 Given a Turn with a budget, when its first reply costs part of the budget and a tool round follows, then the second request carries the reminder with the new total and the remaining amount, in place of the first. Verify: a new unit test at the handle, with the values of `print_budget_stops_before_tool_results_and_updates_the_remaining_amount` in `apps/cli/tests/print.rs`.
- [ ] AC9 Given two Turns submitted one after the other, the first costing part of the budget, when the second reply arrives, then the budget check counts both and the second Turn ends when the sum reaches the limit. Verify: a new unit test at the handle, with the values of `print_budget_is_shared_across_queued_turns_and_prices_only_the_fallback_that_answered`.
- [ ] AC10 Given a budget and a Model with no verified price, when the pricing check runs before dispatch, then it returns the refusal text above, and with a priced Model it returns none. Verify: a new unit test of the check, with the values of `print_limits_reject_invalid_numbers_and_unpriced_budgets_before_dispatch`.
- [ ] AC11 Given a Turn with no budget, then the Session's total still adds the Turn's priced replies, and the cost accessors return what print mode's result records report for the same usage. Verify: a new unit test at the handle; the print tests that read `total_cost_usd` and `modelUsage` pass unchanged.

## Test seam

The handle as a unit with a recording Provider. Print mode's integration tests guard its output, names and assertions unchanged (SC1).

## Edge cases to pin

- A Turn without options runs without either limit, as the shell's Turns do today.
- `--max-budget-usd` and `--max-turns` stay print-only (D19): the shell passes neither.

## Scope

Owns: engine/turn-driver.
Touches shared: `apps/cli/src/adapters/input/print.rs` (its import of the pricing and its call of `Spending::load`), `apps/cli/src/adapters/input/print/records.rs` (its reads of the total and the cost) and `apps/cli/src/adapters/input/cli.rs` (its import of `print::Usd`).
Out of scope: the fallback Model and print mode's events (41); moving print mode onto the driver (42).

## Hints (may be stale)

- Print mode checks the budget and the turn limit inside the `send` closure of `Configured::send` in `apps/cli/src/adapters/input/print.rs`; the pricing is `Spending` in print mode's pricing module, which this ticket moves to `crates/ryuzi-engine/src/application/pricing.rs`.

## Open questions

None.
