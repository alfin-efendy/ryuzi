# P01: Query the native CLI

ID: P01

Status: ready-for-agent

Milestone: M1

Families: F01

Seams: S1

Requires gates: D0

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: none for the [recorded version entry](../clearances/P01.json). Help and parser-error delivery require their own scoped cycles; they are not part of this clearance.

## Delivery

- [ ] `ryuzi --version` alone matches the [version fixture](../../../fixtures/cli/root-version.json) after product identity substitution, without opening a TUI or creating profile or workspace entries.
- [ ] Compare `ryuzi --help` with the [root help contract](../../../fixtures/cli/root-help.json); checking its structure alone does not establish full text parity.
- [ ] `ryuzi --model` without a value matches the [parser error](../../../fixtures/cli/missing-model-value.json) byte-for-byte without opening the TUI.
- [ ] Check the applicable [acceptance seam](../spec.md#testing-decisions-acceptance-seams) for all three. Keep untested conditions unverified; do not mark P01 integrated on the strength of the first entry.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md). A track being open or partially measured is not clearance for this slice.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
