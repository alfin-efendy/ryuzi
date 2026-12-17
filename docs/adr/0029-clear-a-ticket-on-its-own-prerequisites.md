# 0029. Clear a ticket on its own prerequisites, not on its milestone's Status

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: process, delivery process. It changes no product behavior, so it is neither parity nor a deliberate difference.
- Deviates from reference: no
- Spec: product-parity/D27
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: the gate ruling the owner delegated with D27 and D28 after the wave 6 report.

Until this decision, a P ticket waited for milestone gates as well as for its own prerequisites. The [tracker conventions](../agents/issue-tracker.md) required every gate in its `Requires gates:` line to be `Complete` (D0 `Approved`) and its own milestone to be `In progress`, and the [delivery map](../plans/README.md)'s eligibility note added characterized M0 contracts and completed prerequisites. Tickets 19 and 21–64 (the command-and-mention discovery ticket and the tickets from the Provider save-and-disconnect ticket to the release-scope ticket) list `Milestone entry` first in their `Blocked by:` line, and the offline provider-routing ticket lists M1.

On `main` after wave 6, D0 is Approved, M0 and M1 are In progress and M2–M7 are Pending. M1 ends only when the command-and-mention discovery ticket and the draft-editing ticket's M1 scope are integrated ([ADR 0028](0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md), [ADR 0030](0030-close-p03s-m1-scope-in-the-default-renderer.md)). Every M2 ticket therefore waited for M1's last entry, and every later ticket for M2 or M3, even where its own contracts were characterized and its own predecessors had passed.

## Decision

- A P ticket is eligible for clearance as soon as all three hold:
  - D0 is `Approved`;
  - its ticket predecessors have passed their checks: they are integrated on `main`, or they pass in the same wave on a branch this ticket builds on, because the wave's plan runs this ticket after them (an after edge);
  - the contracts of the entry it clears are characterized by fixtures or accepted ADRs.
- The Status of the milestone gates in its `Requires gates:` line, including its own milestone's, does not hold it back.
- Milestone gates keep their exit evidence and their Status cells in the delivery map. They mark milestone completion only. A Status cell still changes only when its exit evidence is met.
- The `Milestone entry` item of each ticket's `Blocked by:` line is satisfied by this decision. Every other item there still applies: named predecessors, accepted contracts for the entry, conditional prerequisites, and any open decision the entry depends on.

Rationale: the owner's priority is a complete, high-quality product delivered fast. Quality rests on each entry's own evidence: a characterized contract, predecessors that have passed, a clearance per entry, and the parity, standards and spec checks before integration. A milestone's Status added no evidence about an entry. It only made ready work wait for unrelated entries, such as an M2 ticket waiting for the last draft-editing key fixtures. Milestones still order the plan and state what a finished stage means.

## Options not chosen

None recorded.

## Consequences

- The delivery map's eligibility note, the [tracker conventions](../agents/issue-tracker.md) and the [ticket index](../plans/ticket-breakdown.md) state this rule. The `Blocked by:` lines of tickets 19 and 21–64, and the offline provider-routing ticket's M1 item, point here. The tickets are not otherwise rewritten.
- This decision changes no Status cell. M1 stays In progress until ADR 0028's exit, with ADR 0030's draft-editing scope, is on `main`, and M2–M7 stay Pending until their own exit evidence is met.
- A ticket that builds on code a milestone used to imply names that base in its clearance. For example, the offline provider-routing ticket extends M1's shell and command registry. Branches that share adapters are stacked, or verified together on the consolidated tip, as the wave 6 report asks.
- Release applicability is unchanged. M7 still needs an explicit disposition for every applicable entry, and a blocked or unverified applicable entry still prevents a full-parity claim.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
