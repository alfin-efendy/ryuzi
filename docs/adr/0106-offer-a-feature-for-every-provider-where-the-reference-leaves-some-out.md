# 0106. Offer a feature for every Provider where the reference leaves some out

- Status: accepted
- Date: 2027-01-01
- Decided by: the owner for the features of the screen; the same rule for the other features is the agent's call, and the owner can take each one back
- Kind: deliberate difference
- Deviates from reference: yes: a feature that the reference turns off for third-party providers is on for every Provider of Ryuzi
- Spec: product-parity/D1; f02-terminal-interaction/D29; f11-peer-and-control-protocols/D16
- Amends: 0001
- Amended by: none
- Superseded by: none

## Context

The changelog after 2.1.337 adds features "except on third-party providers", or for some clouds, or for accounts of the vendor first. Examples of the screen are the dimmed transcript behind a dialog, the address shown for a link, sideways scrolling of wide tables and code, and invisible characters shown by their code. An example outside the screen is the skills that a tool server offers.

None of these needs anything from the vendor. The reference leaves them out because it has one Provider of its own, and the others are customers of a cloud. Ryuzi has no Provider of its own, so the reference's condition has no counterpart in it. Taken literally it would turn the features off for everyone but Anthropic's users, and a screen would look different after a change of Model.

## Decision

- **A feature that needs nothing from the vendor is on for every Provider**, also where the reference leaves third-party providers out, offers it to some accounts first, or needs an administrator to turn it on for such a provider.
- **Its switch stays.** The variable or the setting that turns the feature off in the reference turns it off in Ryuzi, under Ryuzi's name (ADR 0004).
- **What depends on the Model, not on the vendor, follows the Model.** A feature that needs something only some Models have is offered where the Model has it.
- **What needs the vendor's service stays out** or waits, as the service boundary of the root spec and ADR 0076 say.
- **A fixture that was recorded against the mock Provider shows the feature off**, because the reference takes the mock for a third-party provider. The ticket then records the feature with the setting that turns it on, where there is one. Where there is none, the ticket builds it from the strings and the changelog and says so in the ledger's gap.

## Options not chosen

- **As the reference has it: on for Anthropic only.** The features would depend on the Model that is selected at the moment, which no user could explain.
- **Off for everyone until an option turns them on.** Ryuzi would fall behind the reference for the users who come from it, for no gain.

## Consequences

- A decision row of a family spec names the requirements that rest on this record, as f02-terminal-interaction/D29 and f11-peer-and-control-protocols/D16 do.
- A recording of the reference and a test of Ryuzi can differ in whether a feature shows itself. The test says so and names this record.
- A new feature with such a condition needs no new question to the owner. One that costs money, sends data to another place or asks for a right is not covered and is asked about.

## Evidence

- Changelog 2.1.353 and 2.1.354: the entries that f02-terminal-interaction/157 to 159 quote.
- The owner's answer, 2027-01-01.
