# 0074. Keep one executable in layers, with dependencies pointing inward

- Status: accepted
- Date: 2026-12-18
- Decided by: under owner delegation
- Kind: process. An architecture decision that changes no product behavior, so it is neither parity nor a deliberate difference.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Every change crosses the boundaries between the terminal, the operating system, persistence and Provider input and output. A later reader could split the program along other lines.

## Decision

Ryuzi is one executable with layers whose dependencies point inward: `crates/ryuzi-engine/src/domain/`, `crates/ryuzi-engine/src/application/` and `apps/cli/src/adapters/` and `crates/ryuzi-engine/src/adapters/`. Ports and adapters serve terminal, operating-system, persistence and Provider input and output. Terminal rendering and Provider I/O stay in adapters. [ADR 0063](0063-open-a-session-and-drive-a-turn-in-one-engine.md) later moves the terminal program and the engine into separate crates; that move keeps the same direction of dependencies.

## Options not chosen

- Separate executables or crates from the start: more build and release surface for no current use case.

## Consequences

- A port or configuration option is added only when requested behavior needs it.
- `CONTRIBUTING.md` describes the layers.

## Evidence

The architecture section of the root spec `product-parity`.
