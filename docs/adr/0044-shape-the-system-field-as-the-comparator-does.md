# 0044. Shape the system field as the comparator does, with Ryuzi's own text in each block

- Status: accepted
- Date: 2026-12-09
- Decided by: under owner delegation, as an owner ruling
- Kind: parity in structure. The text of each block is Ryuzi's own, as [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) rules for prose sent to the Provider.
- Deviates from reference: no
- Spec: f07/R12
- Amends: none
- Amended by: 0081
- Superseded by: none

## Context

Source: D42 in the wave 8 report.

The workspace-context characterization's [system prompt options](../../tests/fixtures/context/system-prompt-options-print.json) (evidence `1ca9249a-c38f-4cc4-bb57-7115dfd1577a`) and [prompt sources](../../tests/fixtures/context/prompt-sources-print.json) record the comparator's `system` field in print mode. It has three blocks, the same in every prompt form:

- `system[0]`: a billing header line, `x-anthropic-billing-header: cc_version={version}; cc_entrypoint=sdk-cli;`, with no `cache_control`.
- `system[1]`: a one-line identity text with `cache_control` ephemeral. It is 62 characters without an append option. With `--append-system-prompt` or `--append-system-prompt-file` it switches to a longer line of 94 characters.
- `system[2]`: the main system prompt with `cache_control` ephemeral. `--system-prompt` and `--system-prompt-file` replace only this block (both: the file's text with one final LF removed, a blank line, the option's text). An append option adds a blank line and its text after it (both: the file's text, a blank line, the option's text).

The environment message, the instructions reminder and the attribution reminder are unchanged in every case. ADR 0025 makes the prose Ryuzi's own, and the fixture compares only the place of the user's option text. Neither settled whether Ryuzi sends a separate identity block that changes with an append option.

## Decision

**Structure: parity.** Ryuzi's `system` field has the comparator's three blocks in the comparator's order, with `cache_control` where the comparator puts it: none on the first block, and ephemeral on the identity block and on the main prompt.

- The identity block is a block of its own. Ryuzi switches it to a second identity text of its own when an append option is given, and only then.
- The replacing and append options change the blocks exactly as measured, with the same joins, and the environment message and reminders stay as they are.
- What fills each block is Ryuzi's own text, never the comparator's bundled text: its identity lines and its main prompt (ADR 0025). The first block holds Ryuzi's own line where the comparator holds its billing header. That line names no other product and carries no vendor billing key ([ADR 0017](0017-live-proof-against-a-local-ollama-server.md), [ADR 0037](0037-keep-protocol-keys-and-substitute-product-values.md)).

Rationale: a Provider caches by block and by `cache_control` breakpoint, so the block structure decides what a cache hit covers, and what changes when a user adds an append option. Keeping the comparator's structure keeps that behavior. The text in each block is product content that names the program, so it stays Ryuzi's own.

## Options not chosen

None recorded.

## Consequences

- The workspace-context ticket clears the system field against both fixtures. The comparison covers the block count and order, the `cache_control` placement, the identity switch on an append option, the joins of the user's option text and the unchanged environment message and reminders. It does not cover the texts, which the fixtures record only by hash.
- The first block's wording is the workspace-context ticket's to propose, within the rule above.
- Not measured: interactive mode, Remote Control, empty values, a directory, CRLF, a BOM and relative paths for the option files.
- The register's system-prompt row points here.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
