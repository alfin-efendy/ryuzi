# Local issue tracker

The `.scratch/` folder is local working material and is not part of the repository. A link to it from a committed document resolves only in a checkout that has the folder.

Use one directory per feature:

- `.scratch/<feature>/spec.md` holds the specification.
- `.scratch/<feature>/issues/NN-<slug>.md` holds one ticket. Number tickets from `01` within each feature.

Put `Status: <label>` near the top of each ticket, using one of the [triage labels](triage-labels.md). For gated work, record `Milestone:` and `Blocked by:` separately. Check the [delivery map](../plans/README.md) before starting: a readiness label does not satisfy an open prerequisite. Append discussion under `## Comments`.

## Clearance and completion

The [published index](../plans/ticket-breakdown.md) maps stable C and P IDs to canonical tickets. C tickets measure the comparator; they are never implementation assignments. For P tickets, `Requires gates:` lists prerequisite milestones, and D0 must be `Approved`. Under [ADR 0029](../adr/0029-clear-a-ticket-on-its-own-prerequisites.md), the other gates and the ticket's own milestone no longer hold a ticket back: they mark milestone completion only, and ADR 0029 satisfies the `Milestone entry` item of a `Blocked by:` line. A P ticket is eligible for clearance once its predecessors have passed their checks (integrated on `main`, or passing in the same wave on a branch it builds on) and the contracts of its entry are characterized by fixtures or accepted ADRs. `Predecessors:` lists unconditional ticket dependencies. Conditional prerequisites remain in the ticket and must be dispositioned for the specific entry. `none` is not a waiver of the milestone or evidence checks.

Keep `Clearance: pending` until the owner accepts the contract for **each affected entry/mode**, resolves its additional prerequisites and scopes the work. To record clearance, add `.scratch/full-product/clearances/<ID>.json` for the ticket's first entry and `<ID>-<slug>.json` for each later entry ([ADR 0011](../adr/0011-tools-clearances-records-and-raw-captures.md)), and set `Clearance: recorded` in the ticket. Record the entry, seam, family-specific evidence paths (fixtures or accepted ADRs), disposition of conditions and any additional required gates or predecessors. A test-only entry changes no product behavior and has no comparator contract. Its clearance may record its evidence under an `infrastructure` key instead: the tests, reports and rules that define its check, as in [P02-unit-test-root.json](../../.scratch/full-product/clearances/P02-unit-test-root.json) (owner confirmation, 2026-12-07). Never record keys or raw reference captures. Clearance does not authorize work outside its scope.

Keep `Integrated: pending` until the scoped behavior has passed its checks, both review axes are resolved, and the owner has integrated it. Then record the full integrated commit ID. A review report or a worker branch is not integration; dependent tickets require the recorded commit on their base.
