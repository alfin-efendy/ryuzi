# 0075. Send history to another Provider only after explicit consent, checked before every dispatch

- Status: accepted
- Date: 2026-12-18
- Decided by: under owner delegation
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: the comparator serves one vendor, so it has no transfer of history between Providers
- Spec: none
- Amends: none
- Amended by: 0100
- Superseded by: none

## Context

Providers are agnostic, so a Session's history can reach a Provider it has not been sent to. A plain Model switch could carry the history along without the user knowing.

## Decision

History reaches a different Provider only after explicit consent, checked immediately before every dispatch. Only a new, explicitly submitted user prompt releases the first-transfer restriction. Resolving a selector is not consent. Every request path relies on this contract.

**Amended 2026-12-27 (sub-agents on another Provider, ADR 0100).** A sub-agent starts a conversation of its own, which carries none of this history, so in the shell it may go to another Provider after a person allowed that Provider for the Session's sub-agents; that too is checked before every dispatch, each further attempt at a request and those of what such a sub-agent starts included. The yes never releases the main conversation's history, a fork or what an observer is sent. A sub-agent's own conversation goes back only to the Provider it ran on.

## Options not chosen

- Treat the selection of a Model or Provider as consent: surprising, because a switch would send history without a prompt.

## Consequences

- Every request path checks consent immediately before it dispatches.
- A Combo with `continueTurn` is governed by the same rule as recorded in the root spec.

## Evidence

The routing, access and consent section of the root spec `product-parity`.
