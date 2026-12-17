# 0035. Log out of the active Provider only, and say which

- Status: accepted
- Date: 2026-12-08
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference that extends the multi-provider exception of [ADR 0014](0014-providers-and-subscription-login.md) and [ADR 0001](0001-parity-contract.md)
- Deviates from reference: yes: a bare logout disconnects the active Provider only
- Spec: f04/R1; f04/R4; f04/R7; f04/R43
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D32 in the wave 7 report.

The comparator has one account. [`auth logout`](../../fixtures/access/auth-logout-no-credential.json) prints `Successfully logged out from your Anthropic account.` and LF on stdout and exits 0, with or without a credential (evidence `91ea82dd-b939-41fa-a8cf-c167492f0f6f`). [Interactive `/logout`](../../fixtures/access/status-and-logout-interactive-120x40.json) prints the same line on a cleared screen and exits 0 (evidence `333b4f01-4c0e-4acd-9c24-b9bbba3275be`). The Provider save-and-disconnect ticket's cleared entries (the disconnect one provider clearance of the Provider save-and-disconnect ticket) have `/logout <provider>` and `ryuzi auth logout <provider>` disconnect the named Provider and keep the others. A bare `ryuzi auth logout` logs out of every Provider of the build, one line each; the wave 7 report asked whether that is right with several Providers.

## Decision

- **No argument: the active Provider only.** `/logout` and `ryuzi auth logout` with no argument disconnect the active Provider only. Every other Provider stays connected, with its saved credential, its environment credential and its access.
- **A Provider ID argument: that Provider instead.** `/logout <provider>` and `ryuzi auth logout <provider>` disconnect the named Provider, as the Provider save-and-disconnect ticket already does.
- **One line names the Provider.** Each form prints one line naming the Provider it disconnected, in the comparator's words with the Provider's name in place of its own: `Successfully logged out from your <Provider> account.` For Anthropic the line is the comparator's, byte for byte. `ryuzi auth logout --json` gives `{"message":"<that line>"}` and LF, as measured.
- **The active Provider** is the Provider of the Active Model. `ryuzi auth logout` has no Session, so for it the active Provider is the Provider of the Model that [ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md)'s resolver gives a launch with the same settings and environment. When the build has one Provider, that Provider counts as active even with no Model, so the measured case keeps its bytes.
- **Everything else** a bare `/logout` or `ryuzi auth logout` does is what the form with the active Provider's ID does under the Provider save-and-disconnect ticket's cleared contract. In the shell the history stays and an Active Model on that Provider is unset. The comparator's exit after `/logout`, its onboarding reset and its removal of key approvals are effects of a single-account client, and Ryuzi does not copy them.

Rationale: in a client with several Providers, a command with no argument should undo the access the user is using now and say which one it undid. Disconnecting every Provider would silently remove access the user set up separately, against ADR 0001's independence between Providers. Keeping the comparator's line, with the Provider named, keeps the shape that scripts and users know.

## Options not chosen

None recorded.

## Consequences

- The Provider save-and-disconnect ticket's next cycle changes bare `ryuzi auth logout` from every Provider to the active one, adds bare `/logout`, and words `/logout <provider>`'s row with the line above in place of `Logged out of <Name>`. The live three-prompt ticket follows the same rule.
- Owner edit, 2026-12-09, under delegation (carried from the wave 7 report by the wave 8 report): when several Providers are connected and none is active (no Active Model, and the resolver gives none), a bare `/logout` or `ryuzi auth logout` disconnects nothing. It lists the connected Providers, each with its ID, and says to use `ryuzi auth logout <provider-id>` or `/logout <provider-id>`. `ryuzi auth logout` then exits 1. Rationale: with no active Provider there is no "access the user is using now" to undo, and choosing one, or all, would remove access the user did not name. The Provider save-and-disconnect ticket's next cycle words the list in its clearance and tests both forms.
- Not covered by that edit: one connected Provider with none active in a build with several Providers, and a bare logout with no Provider connected. The Provider save-and-disconnect ticket's next cycle proposes them, and until a ruling they stay unverified.
- ADR 0014's Consequences point here.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
