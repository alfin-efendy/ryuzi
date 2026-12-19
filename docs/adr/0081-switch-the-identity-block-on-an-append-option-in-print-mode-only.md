# 0081. Switch the identity block on an append option in print mode only

- Status: accepted
- Date: 2026-12-18
- Decided by: the orchestrator under owner delegation (open behavior follows the comparator, owner ruling 2026-12-14); the shell's identity text by the owner (2026-12-19)
- Kind: parity in structure. The text of each identity block is Ryuzi's own, as [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) and [ADR 0079](0079-word-the-prose-sent-to-the-provider-for-each-provider.md) rule for prose sent to the Provider.
- Deviates from reference: no
- Spec: engine-session-and-turn/R18
- Amends: 0044 (its identity switch only)
- Amended by: none
- Superseded by: none

## Context

[ADR 0044](0044-shape-the-system-field-as-the-comparator-does.md) rests on print mode's recordings. It decides that the identity block switches to a second identity text of Ryuzi's own when an append option is given, and names no mode. Its Consequences list interactive mode as not measured.

Ticket 47 of engine-session-and-turn measured the comparator's shell. The fixture [system prompt options, shell](../../tests/fixtures/context/system-prompt-options-shell.json) records the same three blocks in the same order and with the same `cache_control` placement as print mode. The identity block differs:

- In the shell it is a one-line text of the shell's own, 57 characters, recorded as `{identityShell}`. Print mode's identity is 62 characters without an append option and 94 with one.
- The shell's identity text is byte-identical in all five cases that start: no option, `--system-prompt`, `--system-prompt-file`, `--append-system-prompt` and `--append-system-prompt-file`. An append option does not switch it.

Story 50 of that spec stopped for the identity block, because ADR 0044 as written would switch it in the shell too.

## Decision

The identity switch of ADR 0044 applies to print mode only.

- In print mode, the identity block keeps ADR 0044's rule: Ryuzi's default identity text without an append option, and Ryuzi's second identity text with `--append-system-prompt` or `--append-system-prompt-file`.
- In the shell, the identity block is the Provider's identity text, the one print mode sends without an append option, in every case, with or without an append option. The comparator's shell keeps one identity text in every case, as the fixture records; Ryuzi's shell keeps one too, but not a second text of its own (owner, 2026-12-19: the identity follows the Provider and is not changed per client).
- Each identity text is Ryuzi's own wording (ADR 0025, ADR 0079). No identity text copies the comparator's.
- Everything else in ADR 0044 stands: the three blocks, their order, the `cache_control` placement, the joins of the replacing and append options, and the unchanged environment message and reminders.

Rationale: the open behaviour follows the comparator (owner ruling of 2026-12-14). The comparator's shell keeps one identity text, so a switch in Ryuzi's shell would be a drift that no recording supports. Which text that is, is Ryuzi's own prose (ADR 0079): the owner ruled on 2026-12-19 that the identity follows the Provider and is not reworded for the shell.

## Options not chosen

- **Switch the identity block in both modes, as ADR 0044 reads today.** This keeps one rule for both clients, but it gives the shell a behaviour that the comparator's shell does not have.
- **A shell identity text of its own.** The fixture records a shell text that is not print mode's, and story 50 first built one. The owner ruled against it on 2026-12-19: the identity is the Provider's and is not changed per client. The difference is in wording only, which ADR 0079 leaves to Ryuzi.

## Consequences

- Story 50 of engine-session-and-turn goes ahead. Its test checks that the shell's identity block is present and the same with and without an append option. It does not compare the identity text, which is Ryuzi's own.
- The Session's entrypoint chooses the identity rule, like the other entrypoint choices in engine-session-and-turn's table "What the interactive flag becomes".
- Print mode's tests of the identity switch stay unchanged.
- Not measured: Remote Control. This record decides nothing for it.

## Evidence

- [System prompt options, shell](../../tests/fixtures/context/system-prompt-options-shell.json): `systemField`, its normalizations, and `expected.identity`.
- [System prompt options, print](../../tests/fixtures/context/system-prompt-options-print.json): print mode's identity switch, as ADR 0044 cites it.
