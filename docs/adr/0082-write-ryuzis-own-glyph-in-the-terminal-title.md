# 0082. Write Ryuzi's own glyph in the terminal title

- Status: accepted
- Date: 2026-12-20
- Decided by: the owner (2026-12-20, answered through a question: "icon ✳ lo ganti saja dengan icon ryuzi", "just replace the ✳ icon with Ryuzi's icon")
- Kind: parity, with identity substitution in the terminal title only
- Deviates from reference: yes: the idle title glyph is `▜` in place of the reference's `✳`
- Spec: f02-terminal-interaction/R32
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The reference writes the terminal title as `✳ <product>` at launch and `✳ <topic>` once the Session has a title or a `/rename` name. While a Turn runs it writes `◐ <name>` and `◑ <name>` in turn, about every 960 ms, and the idle title again when the Turn ends. [Title and progress](../../tests/fixtures/terminal/title-and-progress-120x40.json) records these title changes; [forced kill mid-frame](../../tests/fixtures/terminal/forced-kill-mid-frame.json) records a Turn frame as the title a kill leaves.

The product name in the title is already substituted ([ADR 0003](0003-substitute-identity-in-root-help.md)). The glyph `✳` is the reference's mark. Ryuzi's header logo in `view.rs` `LOGO` has its own corner block, `▜` (U+259C).

## Decision

The idle title glyph is Ryuzi's `▜`, in place of the reference's `✳`:

- The title is `▜ <product>` at launch and `▜ <topic>` once the Session has a title or a `/rename` name.
- While a Turn runs, the title animates as the reference's does: `◐ <name>` and `◑ <name>` in turn. The Turn frames are not substituted.
- The scope is the title only. The spinner rows and the `✻ Worked for…` row keep the reference's glyphs.
- One constant holds the glyph, and every place that writes the title uses it (`shell.rs`, `terminal/reading.rs`).
- A comparison with a recording maps the reference's `✳` in a title to `▜`, as it maps the product name.

Rationale: the owner ruled on 2026-12-20 that the title carries Ryuzi's own icon. A title is what a person reads in the tab bar, so it follows the product's identity like the product name does.

## Options not chosen

- **Keep the reference's `✳`.** This stays 1:1 with the recording, but it shows another product's mark in Ryuzi's tab. The owner ruled against it.
- **Substitute the Turn frames and the spinner rows too.** The ruling names the title's glyph only; the animation and the rows keep the reference's glyphs.

## Consequences

- Tests that expect `✳` in a title expect `▜`; the kill test of ticket 14 compares the fixture's Turn frame as recorded.
- Nothing else in R32 changes: the title follows `/rename` under `terminalTitleFromRename`, is cleared at exit, and is never written under `RYUZI_DISABLE_TERMINAL_TITLE` ([ADR 0004](0004-own-profile-and-environment-namespace.md) names the variable).

## Evidence

- [Title and progress](../../tests/fixtures/terminal/title-and-progress-120x40.json): `launches[*].expect` and the normalizations.
- [Forced kill mid-frame](../../tests/fixtures/terminal/forced-kill-mid-frame.json): `launches[0].expect.title`.
