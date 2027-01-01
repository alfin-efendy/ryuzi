# 0023. Show the trust dialog's "Security guide" without a link

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: deliberate difference.
- Deviates from reference: yes: the trust dialog's Security guide row has no link, and the external-imports dialog leaves the link's row blank
- Spec: f07/R4; f09/R33
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The comparator's trust dialog has a ` Security guide` row ([first run, 120x40](../../tests/fixtures/terminal/first-run-120x40.json) row 11, [80x24](../../tests/fixtures/terminal/first-run-80x24.json) row 13, [trust decline](../../tests/fixtures/terminal/trust-decline.json), [trust across two workspaces](../../tests/fixtures/terminal/trust-two-workspaces.json), [trust in a repository subfolder and the home directory](../../tests/fixtures/terminal/trust-git-subfolder-and-home.json)). It links the words with OSC 8 to its vendor's security documentation (`{securityDocsUrl}` in the first-run fixture). Ryuzi has no published documentation URL, and no register entry tracked the difference. The trust dialog work's trust dialog clearances, not yet integrated, already draw the row as plain text and call the link a known difference.

## Decision

- Ryuzi draws the same words, ` Security guide`, in the same row and cells, without an OSC 8 hyperlink.
- This holds until Ryuzi has a published documentation URL. A later decision then names the link target.
- The [compatibility register](../specs/2026-12-18-f02-terminal-interaction/research/register.md) tracks the difference under F02.

Rationale: linking to the comparator's documentation would send Ryuzi's users to another product's guidance, and a made-up address would be a broken link. Keeping the words keeps the dialog's layout and rows at parity.

**Amended 2027-01-01 (the external-imports dialog).** The same rule holds for the row in which the external-imports dialog links the comparator's security documentation. That row is the address itself, with no words of its own, so Ryuzi leaves it blank and keeps the rows below it in place. This holds until Ryuzi has a published documentation URL. [ADR 0043](0043-approve-external-imports-as-the-comparator-does.md) covers the rest of that dialog.

**Amended 2027-01-01 (the dialog of 2.1.358).** Since 2.1.353 the reference's trust dialog shows only the folder or repository that is being trusted, one warning and a documentation link. Ryuzi draws that dialog. The rule of this record holds for its documentation row: Ryuzi draws the row's words, whatever they are in the recording, in the same cells and without a hyperlink, and it leaves the row blank where the row is an address and has no words of its own.

## Options not chosen

None recorded.

## Consequences

- A comparison of rendered cells is unaffected: OSC 8 changes no cell. A comparison of the output bytes leaves out the comparator's OSC 8 open and close sequences around the words.
- The onboarding security notes print `Learn more: {securityDocsUrl}` as text, not as a link. That row belongs to fresh-profile onboarding and is decided with that entry; this decision covers the trust dialog only.

## Evidence

Source: D21 in the wave 4 report.
