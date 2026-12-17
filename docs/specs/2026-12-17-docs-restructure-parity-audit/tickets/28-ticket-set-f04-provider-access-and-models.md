---
id: docs-restructure-parity-audit/28
type: task
title: "Cut the ticket set of family f04-provider-access-and-models"
status: ready-for-agent
blocked_by: [10]
covers: [R15]
areas: [family-f04-tickets]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Cut the ticket set of family f04-provider-access-and-models

## Outcome

`docs/specs/<date>-f04-provider-access-and-models/tickets/` holds a ticket set in the `to-ticket` format that the owner approved, and the ticket cells of `ledger.md` name its tickets. Demo path: `tickets.mjs plan --list` on the folder shows every requirement that is not withdrawn covered.

## Why

The family's open work, cut from its approved spec. Spec: docs-restructure-parity-audit R15, Design "Tickets".

## Interfaces

Consumes (exists at this ticket's base):
- `docs/specs/<date>-f04-provider-access-and-models/spec.md` (from 10)
- `docs/specs/<date>-f04-provider-access-and-models/ledger.md` (from 10)
Produces (exact, because 43 builds on it):
- `f04-provider-access-and-models/<NN>`: the ticket ids that the ledger's ticket cells name.

## Acceptance criteria

- [ ] AC1 `tickets.mjs check` exits 0 on the folder, and `tickets.mjs approve` has recorded the owner's yes and both digests. Verify: `tickets.mjs check`.
- [ ] AC2 Every `partial`, `measured` or `unmeasured` row of `ledger.md` names an open work ticket of the set that covers its requirement. Verify: `make docs-check` prints no failure of check 2 for the family folder.
- [ ] AC3 One task titled "Delivered before this plan" has status `done`, covers every `delivered` requirement and points at `ledger.md`. One `draft` story covers every `deferred` requirement. Verify: the coverage table of `tickets.mjs plan --list`.

## Test seam

No test: a ticket set, verified by `tickets.mjs check` and `make docs-check`.

## Scope

Owns: family-f04-tickets, and the ticket column of the family's `ledger.md`.
Touches shared: none.
Out of scope: building any of the family's tickets, changing the approved family spec.

## Hints (may be stale)

- Run the `to-ticket` skill on the family spec, with the tickets beside it as local files.
- `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\to-ticket\scripts\tickets.mjs`.

## Open questions

None.
