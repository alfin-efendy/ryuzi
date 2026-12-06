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

Blocked by: none for the recorded entries: [root version](../clearances/P01.json), [root help](../clearances/P01-root-help.json), [`--model` without a value](../clearances/P01-missing-model-value.json) and [`-h`/`-v` alone](../clearances/P01-short-aliases.json). Every other invocation requires its own scoped cycle; root help rows with undecided identity spans stay unverified.

## Delivery

- [ ] `ryuzi --version` alone matches the [version fixture](../../../fixtures/cli/root-version.json) after product identity substitution, without opening a TUI or creating profile or workspace entries.
- [ ] Compare `ryuzi --help` with the [root help contract](../../../fixtures/cli/root-help.json); checking its structure alone does not establish full text parity.
- [ ] `ryuzi --model` without a value matches the [parser error](../../../fixtures/cli/missing-model-value.json) byte-for-byte without opening the TUI.
- [ ] Check the applicable [acceptance seam](../spec.md#testing-decisions-acceptance-seams) for all three. Keep untested conditions unverified; do not mark P01 integrated on the strength of the first entry.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md). A track being open or partially measured is not clearance for this slice.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, workflow under owner delegation: root help, `-h`/`-v` and `--model` without a value pass `root_help_in_a_fresh_pipe`, `short_aliases_in_a_fresh_pipe` and `missing_model_value_in_a_fresh_pipe` on `p01/w1-p01-root-help-and-parser-error`; all three failed against the stub first. A differential against the pinned comparator, two fresh runs per side for each case at piped EOF, matched stdout, stderr, status and empty directories after the ADR 0001 substitutions and the recorded re-wrap. `--model` matched byte-for-byte, and `--version` still matched. Evidence: `2584e683-08e7-4721-bf0d-54adde3da346`. Unverified: the 10 help rows with undecided identity spans, help on a terminal or at other widths, and every invocation outside the recorded entries. Review and integration are pending.
