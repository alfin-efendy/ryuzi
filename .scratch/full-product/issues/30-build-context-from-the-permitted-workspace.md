# P16: Build context from the permitted workspace

ID: P16

Status: ready-for-agent

Milestone: M3

Families: F07, F09

Seams: S1, S3, S4

Requires gates: D0, M1, M2

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). The six wave 9 entries (instruction files, the system field, environment context, file mentions, the interactive Loaded rows and the varied-input inspection) are cleared on C07's fixtures and ADRs 0026, 0043 and 0044 ([P16.json](../clearances/P16.json) and the P16-*.json files beside it); the external-imports dialog stays blocked on its C07 fixture.

## Delivery

- [ ] Vary the working root, added directory, prompt source and attachment one at a time. Inspect the request at its destination; only eligible `AGENTS.md` instructions are read as project instructions.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C07](07-characterize-workspace-context.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation:
  - [ADR 0043](../../../docs/adr/0043-approve-external-imports-as-the-comparator-does.md) (D41): imports from outside the workspace load when `hasAgentsMdExternalIncludesApproved` is set in Ryuzi's profile state. P16 clears both cases against `import-paths-and-cycles-print.json`; the dialog waits for C07's fixture.
  - [ADR 0044](../../../docs/adr/0044-shape-the-system-field-as-the-comparator-does.md) (D42): the system field keeps the comparator's three blocks, order, `cache_control` placement and append switch, with Ryuzi's own text. P16 proposes the first block's wording.
  - Confirmation: a child folder's `AGENTS.md` takes a child `CLAUDE.md`'s shape, a reminder after the `tool_result` and a `Loaded` row ([ADR 0026](../../../docs/adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md)).
