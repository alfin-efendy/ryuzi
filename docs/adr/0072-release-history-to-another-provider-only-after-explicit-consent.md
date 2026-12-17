# 0072. Send history to another Provider only after explicit consent, checked before every dispatch

- Status: accepted
- Date: 2026-12-18
- Decided by: under owner delegation
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: the comparator serves one vendor, so it has no transfer of history between Providers
- Spec: product-parity
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Providers are agnostic, so a Session's history can reach a Provider it has not been sent to. A plain Model switch could carry the history along without the user knowing.

## Decision

History reaches a different Provider only after explicit consent, checked immediately before every dispatch. Only a new, explicitly submitted user prompt releases the first-transfer restriction. Resolving a selector is not consent. Every request path relies on this contract.

## Options not chosen

- Treat the selection of a Model or Provider as consent: surprising, because a switch would send history without a prompt.

## Consequences

- Every request path checks consent immediately before it dispatches.
- A Combo with `continueTurn` is governed by the same rule as recorded in the root spec.

## Evidence

The routing, access and consent section of the root spec `product-parity`.
