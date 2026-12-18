---
id: engine-session-and-turn/40
type: task
title: "The Turn driver enforces the budget and the turn limit"
status: ready-for-agent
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
- The pricing that print mode's `Spending` holds today lives in the engine.

## Acceptance criteria

- [ ] AC1 Given a Turn with a budget below the cost of its first reply, when the reply arrives, then the driver ends the Turn with the budget result and the cost that print mode reports today for the same reply. Verify: a new unit test at the handle, with the values of print mode's existing budget test.
- [ ] AC2 Given a turn limit of 1 and a reply that holds a tool call, when the driver runs the Turn, then it ends the Turn after one round with print mode's turn-limit result. Verify: a new unit test at the handle.
- [ ] AC3 Given a Turn with a budget and a foreground sub-agent call whose reply costs more than the budget left, when the sub-agent's reply arrives, then the driver charges it to the budget and ends the Turn with `Error: Exceeded USD budget (<limit>)`, as print mode does. Verify: a new unit test at the handle. Print mode has no integration test of this case at local main, so the test first pins print mode's result at this ticket's base and then checks the driver against the same values.
- [ ] AC4 Given a Turn with a budget and a WebFetch call whose helper reply costs more than the budget left, when the helper's reply arrives, then the driver charges it and ends the Turn with `Error: Exceeded USD budget (<limit>)`. Given a helper Model without verified pricing, the call fails with `Cannot enforce --max-budget-usd without verified helper Model pricing.` Verify: a new unit test at the handle, one case each, pinned first against print mode's result at this ticket's base, as in AC3.
- [ ] AC5 Given a Turn with a budget on a metered recipient, when the conversation's request or a sub-agent's request makes an automatic follow-up without usage, then the driver interrupts it and the Turn fails with `Cannot enforce --max-budget-usd before an automatic follow-up without usage.`. A sub-agent's follow-up on `opencode-free` outside a Combo is not refused, as today. Verify: a new unit test at the handle, one case each. The conversation case uses the values of `print_budget_refuses_an_automatic_follow_up_without_a_usage_checkpoint` in `apps/cli/tests/print.rs`; the sub-agent cases are pinned first against print mode at this ticket's base, as in AC3.
- [ ] AC6 Given a Turn that launches a sub-agent in the background, when the sub-agent's run spends tokens, then they come with the Turn's result apart from the Turn's own usage, with the figures print mode reports today. Verify: a new unit test at the handle, with the values of `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` (24 input tokens in the Turn's usage, 48 in the run's).
- [ ] AC7 Given the code after this ticket, then `apps/cli/src/adapters/input/print/pricing.rs` no longer exists, and print mode reads the pricing from the engine. Verify: the file is gone; `apps/cli/tests/print.rs` passes unchanged.

## Test seam

The handle as a unit with a recording Provider. Print mode's integration tests guard its output, names and assertions unchanged (SC1).

## Edge cases to pin

- A Turn without options runs without either limit, as the shell's Turns do today.
- `--max-budget-usd` and `--max-turns` stay print-only (D19): the shell passes neither.

## Scope

Owns: engine/turn-driver.
Touches shared: `apps/cli/src/adapters/input/print.rs` (its import of the pricing).
Out of scope: the fallback Model and print mode's events (41); moving print mode onto the driver (42).

## Hints (may be stale)

- Print mode checks the budget and the turn limit inside the `send` closure of `Configured::send` in `apps/cli/src/adapters/input/print.rs`; the pricing is `Spending` in `apps/cli/src/adapters/input/print/pricing.rs`.

## Open questions

None.
