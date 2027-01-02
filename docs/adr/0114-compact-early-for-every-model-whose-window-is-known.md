# 0114. Compact early for every Model whose window is known

- Status: accepted
- Date: 2027-01-02
- Decided by: the owner
- Kind: deliberate difference
- Deviates from reference: yes: a Claude 4.5 Model without a chosen window compacts at the same threshold as every other Model
- Spec: f07/R37
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The reference build 2.1.358 compacts a conversation by itself 33,000 tokens before the window is full. Without a window that the user chose, it leaves out four Model names: `claude-sonnet-4-5`, `claude-sonnet-4-5[1m]`, `claude-opus-4-5` and `claude-haiku-4-5`. No reported count starts a summary there. With a chosen window the two that were tried compact as the others do ([recorded runs](../../tests/fixtures/context/auto-compact-threshold-print.json), cases `no-window-*` and `window-200000-*`). The conversation then grows until the Provider refuses a request as too long, and the reference compacts once after that refusal.

Ryuzi has no built-in list of Models ([ADR 0001](0001-parity-contract.md)). It also serves Providers that do not refuse a long request. A local server may cut the beginning of the conversation off without a word.

## Decision

Ryuzi compacts at the threshold for every Model whose window it knows, from a setting, a variable or the Provider's listing. No Model name is left out. A Model whose window nobody reports stays without automatic compaction, as today, and a refusal as too long is answered by one compaction and one retry for every Model.

## Options not chosen

- **Do the same as the reference.** Ryuzi would carry a list of Model names for one exception. Behind a Provider that cuts off in silence, a 4.5 Model would lose the beginning of the conversation.

## Consequences

- A session with a 4.5 Model compacts earlier in Ryuzi than in the reference, and does not run into the refusal first.
- The cases `no-window-claude-sonnet-4-5`, `no-window-claude-sonnet-4-5[1m]`, `no-window-claude-opus-4-5`, `no-window-claude-haiku-4-5` and `no-window-claude-haiku-4-5-20251001` of the fixture are this difference. Its other cases are contracts.

## Evidence

- `tests/fixtures/context/auto-compact-threshold-print.json`, recorded from 2.1.358 on 2027-01-02.
- The owner's answer of 2027-01-02.
