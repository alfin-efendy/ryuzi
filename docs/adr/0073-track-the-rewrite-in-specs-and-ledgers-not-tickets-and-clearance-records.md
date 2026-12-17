# 0073. Track the rewrite in specs and ledgers, not in tickets and clearance records

- Status: accepted
- Date: 2026-12-18
- Decided by: under owner delegation
- Kind: process decision. It changes no product behavior, so it is neither parity nor a deliberate difference.
- Deviates from reference: no
- Spec: docs-restructure-parity-audit/R26
- Amends: 0011
- Amended by: none
- Superseded by: none

## Context

The docs-restructure-parity-audit spec (R26) names this record 0070. Records 0070 to 0072 were accepted on `main` while the rewrite ran, so this record and the three that follow it take the next free numbers, 0073 to 0076.

The delivery of the rewrite was tracked by tickets with hand-ticked boxes, a delivery map with milestone gates, and clearance records per ticket. [ADR 0029](0029-clear-a-ticket-on-its-own-prerequisites.md) set the rule for clearing a ticket. The check boxes, the headers and the register disagreed with the code, and the owner could not tell what was finished. The reference capabilities were listed in one register that no check read.

## Decision

- Each capability of the reference is a requirement in a spec under `docs/specs/`: one root spec and one spec per family. The state of a requirement and its proof live in the family's `ledger.md`, not in hand-ticked boxes.
- Work is planned as tickets in each spec's `tickets/` folder, in the format of the `to-ticket` skill. A ticket keeps its acceptance check boxes; the state of a requirement does not depend on them.
- A change that lands a behavior updates the state and proof of its rows in `ledger.md`, runs `make docs-index` and commits the new `index.md`. `make docs-check` verifies ledgers, surface lists, paths, ADRs and old ids.
- ADR 0029 is superseded. Milestones remain an order of work and gate nothing. A ticket is ready when its `blocked_by` tickets are done.
- ADR 0011 no longer names clearance files: its rule that a ticket's first clearance is `<ID>.json` and later ones `<ID>-<slug>.json` is dropped, since clearance records are gone. The rest of ADR 0011 stands.
- `docs/` holds only `adr/` and `specs/`. `AGENTS.md` is the only instruction file.

## Options not chosen

- Keep the delivery map and tickets and fix their boxes by hand. The same drift would return, because nothing checks a box against the code.
- One ledger for the whole product. A family-sized ledger is small enough for one agent to read and update in one change.

## Consequences

- A reader finds the state of a capability in one row with its proof, checked by `make docs-check`.
- Wave reports, clearance keys and the question of which ticket may be cleared have no replacement beyond `blocked_by` and the ledger.
- Every later change that lands a behavior touches `ledger.md` and `index.md`.

## Evidence

The root spec `product-parity` and `docs/specs/2026-12-17-docs-restructure-parity-audit/spec.md` (D11, D16, R16).
