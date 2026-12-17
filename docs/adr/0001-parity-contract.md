# 0001. Measure parity by observable behavior

- Status: accepted
- Date: 2026-12-06 (date of the first commit)
- Decided by: not recorded
- Kind: parity (agent's call)
- Deviates from reference: yes: multi-provider authentication and Model selection are the functional exception
- Spec: f15/R13; product-parity/D1; product-parity/D33
- Amends: none
- Amended by: 0026; 0036
- Superseded by: none

## Context

None recorded.

## Decision

Ryuzi matches observable behavior while keeping its own executable, branding, and global data directory. It reads project instructions only from `AGENTS.md` and does not depend on another application's installation, sessions, or credentials.

## Options not chosen

None recorded.

## Consequences

- Compare against the pinned external baseline in Windows Terminal. Given the same input, terminal size, and model responses, compare rendered terminal cells, keyboard interactions, screen transitions, command results, stdout, stderr, and exit codes. Use Ryuzi's own name and assets when checking branded regions. Untested behavior and platforms remain unverified.
- Accepted harness limitation (2026-12-07, under owner delegation): until the Windows Terminal certification (product-parity/D33) (M7), the inbox Windows console host (conhost) under [conpty-capture](../../tools/conpty-capture/README.md) is the comparison terminal for seam S2, because the harness cannot launch the console host bundled with Windows Terminal (access denied). A conhost comparison is not a Windows Terminal result; the Windows Terminal comparisons move to that certification.
- Multi-provider authentication is the functional exception. `/login [provider]` adds provider access without changing a usable active model. Only an empty session with no active model may adopt an available provider default. If there is no usable selection and no eligible default, direct the user to `/model`; login never chooses a destination for existing history.
- `/model` retains the reference interaction pattern. Model IDs come from provider catalogs or user configuration, not a built-in list. Display each ID unchanged and send the selected ID unchanged to its provider on the next request. In the CLI, use `--model <provider-id>::<model-id>` to disambiguate; only the first `::` separates the provider. An ambiguous bare ID fails without dispatch. Owner edit, 2026-12-08: [ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md) (D33) gives print and interactive modes one resolver. A bare ID resolves to the active Provider first, then to the single connected Provider that serves it, and is ambiguous only among several connected Providers. After a login, a launch-configured Model without access stays if the new Provider serves it; otherwise, in an empty Session, the new Provider's Default Model replaces it, with a notice.
- In a session with history, selecting a different provider or selecting from no usable model requires informed consent. Name the destination and explain that the next explicitly submitted user prompt will include history. Cancellation keeps the current selection (possibly none). Confirmation changes routing only: no helper, fallback or delegated request can send session content to that destination before the prompt.
- Instruction files (2026-12-07, under owner delegation): `AGENTS.md` takes the place of the comparator's `CLAUDE.md` in every source it reads, with `~/.ryuzi/AGENTS.md`, `AGENTS.local.md`, `.ryuzi/AGENTS.md` and `.ryuzi/rules/` as the user, local, alternate and rules counterparts ([ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md)). Ryuzi still reads no `CLAUDE` name.

## Evidence

None recorded.
