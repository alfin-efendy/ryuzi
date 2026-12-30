# 0077. Build memory editing, auto memory and auto-dream as the comparator does

- Status: accepted
- Date: 2026-12-18
- Decided by: the owner
- Kind: parity, with two deliberate differences
- Deviates from reference: yes: the documentation link stays omitted, and auto-dream is available without the vendor flag
- Spec: f07/R32; f07/R33; f07/R42; f07/R44
- Amends: 0055 (its memory editing and automatic memory parts only)
- Amended by: none
- Superseded by: none

## Context

[ADR 0055](0055-keep-inspection-read-only-and-grants-explicit.md) made `/memory` a read-only viewer. It omitted the comparator's auto-memory switch, folder launcher and documentation link, and offered no editing, folder opening or automatic memory service. On 2026-12-17 the owner ruled that Ryuzi stays a one-to-one rewrite whose only difference is agnostic Providers. On 2026-12-18 the owner was asked whether to build tickets f07/29 to f07/31 one-to-one as the comparator does and amend ADR 0055, and answered "ya semua" (yes, all of them).

## Decision

Ryuzi builds these memory features as the comparator does:

- **Editing.** Enter on a file row of the Memory panel opens that file in the editor of `$VISUAL`, then `$EDITOR`, then `start /wait notepad`, the comparator's one fallback. A missing file is created empty first. The panel closes and prints the comparator's result lines.
- **The panel's auto-memory rows.** The panel shows the `Auto-memory` switch, which writes `autoMemoryEnabled` to the user settings, and the `Open auto-memory folder` row, which creates the folder and opens it in the file manager.
- **Auto memory.** The `MEMORY.md` index of the project's auto-memory folder is read into the context, and the model saves memories in that folder. `autoMemoryEnabled`, `autoMemoryDirectory`, `RYUZI_DISABLE_AUTO_MEMORY` and `--bare` decide it, as their comparator counterparts do. The folder lies in Ryuzi's profile, and the prose of the system prompt section is Ryuzi's own ([ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md)).
- **Auto-dream.** `autoDreamEnabled` turns the background consolidation of saved memories on or off, with the comparator's thresholds, lock and limits. Ryuzi has no flag service, so it behaves as the comparator does when the vendor's flag marks the feature available and not enabled (f07 spec D15).

File names follow [ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md), and the profile and variable names follow [ADR 0004](0004-own-profile-and-environment-namespace.md): Ryuzi opens `AGENTS.md` where the comparator opens `CLAUDE.md`, and reads `RYUZI_DISABLE_AUTO_MEMORY` where the comparator reads `CLAUDE_CODE_DISABLE_AUTO_MEMORY`.

The rest of ADR 0055 stands: Session records and exports, counting and compaction (the `Reference window` row of the context report), permissions and user contributions. The Memory panel's documentation link stays omitted, because it points at the vendor's documentation and Ryuzi has no documentation site (f07 spec D14).

## Options not chosen

- Keep the read-only viewer of ADR 0055: it contradicts the owner's one-to-one ruling.
- Build editing alone and leave auto memory out: the owner asked for all three tickets.

## Consequences

- f07 R33, R42 and R44 lose `Deviates: ADR 0055`. R32 keeps it for the documentation link, and R34 for the `Reference window` row.
- f07 tickets 29, 30 and 31 become ready for an agent. Each first records the comparator where no recording exists.
- Account, organization and team memory (f07 R45) stay deferred under [ADR 0076](0076-wait-for-ryuzis-own-hosts-for-capabilities-that-need-a-host-or-the-vendors-services.md).

## Evidence

- The owner's answer of 2026-12-18, recorded in f07 spec D4: asked whether to build tickets f07/29 to f07/31 one-to-one and amend ADR 0055, the owner answered "ya semua" (yes, all of them).
- The owner's ruling of 2026-12-17, quoted in the f07 spec's Intent and success.
- The [empty-workspace panel](../../tests/fixtures/context/memory-panel-empty-120x40.json) records Enter creating an empty profile file and starting `$VISUAL`. The [panel with files](../../tests/fixtures/context/memory-and-context-120x40.json) records the `Auto-memory  on` and `Open auto-memory folder` rows.
- Static reading of the comparator's bundle: the editor choice and the result lines (chunk-tbb2gk8r.js, chunk-fb4eb9r9.js, whose `resolve()` falls back to `start /wait notepad` alone), auto memory (chunk-48dbct1s.js, chunk-jr8btpsj.js, chunk-apeq4vjx.js), and auto-dream behind the vendor flag `tengu_onyx_plover` (chunk-68srw76b.js).
