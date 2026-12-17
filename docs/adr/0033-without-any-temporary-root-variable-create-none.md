# 0033. Without TEMP, TMP, SystemRoot or windir, create no temporary directory and name them when one is needed

- Status: accepted
- Date: 2026-12-08
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference
- Deviates from reference: yes: with none of TEMP, TMP, SystemRoot and windir set, Ryuzi creates no temporary directory
- Spec: f01/R17
- Amends: 0019, 0031
- Amended by: none
- Superseded by: none

## Context

Source: D30 in the wave 7 report. It amends [ADR 0031](0031-without-temp-or-tmp-use-systemroot-temp.md) and [ADR 0019](0019-leave-at-most-an-empty-ryuzi-temporary-directory.md).

ADR 0031 has Ryuzi use `SystemRoot`, else `windir`, plus `\temp` when neither TEMP nor TMP is set, and create no `ryuzi/` when neither of those is set either. It left to an owner edit whether Ryuzi follows the comparator once the CLI-arguments characterization measured that case.

The CLI-arguments characterization's wave 7 fixture, [temporary root without TEMP or TMP](../../tests/fixtures/print/temporary-root-without-temp-or-tmp.json) (evidence `09c4fbb8-7b62-4387-b3e0-884107ebd033`), measured five arrangements twice each, with `SystemRoot` and `windir` pointed into the run's own directories. Every case agrees with the static reading ADR 0031 cites. With neither `SystemRoot` nor `windir` set, the comparator uses the literal relative path `undefined\temp` of the working directory: it creates `undefined/`, `undefined/temp/` and `undefined/temp/claude/` in the workspace. The print-result ticket's wave 7 differential (`d4fb661c-0cc5-4c22-a7cc-e4520c67f8ff`) and parity check (`a4dd3062-908e-4752-aa4f-54f938542bc1`) compared Ryuzi with the five cases. Ryuzi follows ADR 0031's first two steps and, in that case, creates nothing (the temporary root fallback clearance of the print-result ticket).

## Decision

- **Ryuzi never creates `undefined\temp`.** Neither that path nor any part of it appears in the workspace or the working directory.
- **No temporary root, no temporary directory.** With none of TEMP, TMP, `SystemRoot` or `windir` set (and no `RYUZI_TMPDIR`, which ADR 0019 reads first), an empty value counting as unset, Ryuzi has no temporary root. It creates no temporary directory and no `ryuzi/`. A run that needs no temporary file goes on unaffected.
- **An operation that needs one fails with one line.** If an operation needs a temporary file or directory and there is no root, it does not run. Ryuzi writes one line to stderr that names the variables: `Error: No temporary directory is available. Set TEMP, TMP, SystemRoot or windir.` The operation's own entry decides what fails with it (the process, a Turn or one tool call) and records the line's bytes in its clearance. No entry on `main` needs a temporary file today: the empty `ryuzi/` of ADR 0019 is the only thing Ryuzi makes there, and it is simply not made.

Rationale: `undefined\temp` comes from a missing value turned into text, not from a choice, and following it would write the product's state into the user's project. ADR 0019 allows at most an empty `ryuzi/`, and only where the comparator leaves `claude/`, so creating none stays within it. A later failure with no explanation would be hard to diagnose. One line that names the four variables says how to fix it.

## Options not chosen

None recorded.

## Consequences

- ADR 0031's last bullet and its Consequences, and ADR 0019's owner edit and lookup bullet, cite the fixture and point here.
- The print-result ticket's lookup already behaves this way (`crates/ryuzi-engine/src/adapters/output/temporary.rs`: no root, nothing created), so no code changes now. The first entry that needs a temporary file adds the line and a test for it.
- In comparisons, the comparator's `undefined/temp/claude/` in the workspace is this deliberate difference: Ryuzi's workspace stays empty.
- The fixture's other effects of these arrangements are not decided here: the comparator's runtime refusal that names its runtime when `SystemRoot` is unset, and its `FailedToOpenSocket` attempts when `SystemRoot` names another directory. Ryuzi's own socket layer also fails in all five cases (os error 10106, `d4fb661c-…`), so its request fails with its Provider failure line. Those belong to the Anthropic-stream ticket and the Turn-bounds ticket.
- Platforms other than Windows are outside this decision.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
