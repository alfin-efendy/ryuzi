# 0051. Keep Ryuzi's absolute rows below a header of combining marks on conhost

- Status: accepted
- Date: 2026-12-12
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference on conhost, decided again at the ticket that closes the release scope against evidence.
- Deviates from reference: yes: Ryuzi keeps its absolute row placement below a header row whose combining marks conhost gives cells of their own
- Spec: f02/R11
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D56 in the wave 9 report.

The terminal-input characterization's [mode footer below a header path of combining sequences](../../tests/fixtures/terminal/header-combining-footer-row-120x40.json) (evidence `e28d5578-a39b-4ded-b73c-ab09b7ea57fc`) measures the comparator at 120x40 on conhost, the harness's console host. The workspace path holds 70 × (e U+0301) in the comb-long-fs case and 70 × U+00E9 in the comb-long-nf case:

- Once the path is normalized to NFC, the comparator writes the same bytes in both cases: the header row as 116 cells by its own count, then only relative moves down to the footer.
- Conhost gives each combining mark a cell of its own. In comb-long-fs the header row wraps onto a second buffer row, and every later row lands one row lower. The footer's cursor-down from the last row is clamped, and its first half is written over the lower rule. On the harness, rows 35 to 39 show the effort notice, a rule, `❯`, `──⏵⏵─auto─mode─on` with the rest of the rule, and `(shift+tab to cycle) · ← for agents` alone from cell 18.
- In comb-long-nf the footer is in its place.
- Not covered: Windows Terminal itself, whose console host may give the mark no cell of its own.

Ryuzi counts the sequence as one cell too, and places each row absolutely. The parity run of the default renderer (evidence `694b6f36-cf78-48de-b5e2-598987e0358d`) matched comb-long-nf with 0 differing items. In comb-long-fs Ryuzi's rows stay where its frame puts them, one row higher than the comparator's on the harness (the wave 9 fixtures clearance).

## Decision

**On conhost: deliberate difference.** Ryuzi keeps its absolute row placement below a header row whose combining marks conhost gives cells of their own. It does not reproduce rows 35 to 39 of comb-long-fs. Those rows stay narrowed in the wave 9 fixtures clearance and the header-wide-and-emoji-paths clearance.

**Decided again when the release scope is closed.** That closing measures comb-long-fs and comb-long-nf in Windows Terminal.

- If the comparator's rows there equal comb-long-nf's, Ryuzi's layout is parity there, and this difference is confined to the harness host.
- If the comparator's footer is displaced there too, this ruling is decided again as a parity item.

Rationale: the fixture shows that the comparator's bytes do not depend on the path's form, and that conhost's cell for the mark displaces its footer onto the lower rule. Both programs count the sequence as one cell. Reproducing the displacement would need host detection that the harness itself defeats. It would also put at risk the Windows Terminal layout, which [ADR 0001](0001-parity-contract.md) names as the baseline and which no one has measured yet.

## Options not chosen

None recorded.

## Consequences

- The ticket that closes the release scope against evidence carries the Windows Terminal measurement of comb-long-fs and comb-long-nf as an unchecked Delivery item.
- The wave 9 fixtures clearance no longer calls the cause "a host-dependent defect": it says what the fixture says, and cites this decision.
- The entry 53 of the terminal-input characterization and the owner question of the ticket that edits a draft and leaves the terminal clean no longer wait on a decision. The register's row for the fixture points here.

## Evidence

None recorded.
