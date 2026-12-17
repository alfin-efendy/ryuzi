# 0043. Approve AGENTS.md imports from outside the workspace as the comparator approves CLAUDE.md imports

- Status: accepted
- Date: 2026-12-09
- Decided by: under owner delegation, as an owner ruling
- Kind: parity, with the file name substituted as in [ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md), and the profile state of [ADR 0004](0004-own-profile-and-environment-namespace.md)
- Deviates from reference: no
- Spec: f07/R4; f07/R12
- Amends: 0026
- Amended by: none
- Superseded by: none

## Context

Source: D41 in the wave 8 report. It completes ADR 0026's import rules.

The workspace-context characterization's [import paths, code and cycles](../../fixtures/context/import-paths-and-cycles-print.json) (evidence `e434e588-cb76-4d2b-8884-961711752fff`) records the comparator's imports that leave the workspace. A project file's imports by `../`, by an absolute path outside the workspace and by `~/` are dropped silently. With `hasClaudeMdExternalIncludesApproved` (and `hasClaudeMdExternalIncludesWarningShown`) set true for the project in the profile's `.claude.json`, all three load as project sources, in import order. The user file's imports load without approval. By static reading, the interactive mode shows an external-imports dialog that sets the flag, and print mode never asks. The dialog was not measured. ADR 0026 made the import rules parity but named no counterpart of the flag or the dialog, so the approved case had no Ryuzi path.

## Decision

**The approval: parity, with Ryuzi's names.**

- The flag is `hasAgentsMdExternalIncludesApproved`, in the project's entry of Ryuzi's profile state (`~/.ryuzi.json`, or `.ryuzi.json` in `RYUZI_CONFIG_DIR`; ADR 0004). It is the counterpart of `hasClaudeMdExternalIncludesApproved`, with ADR 0026's file name substituted. The comparator's companion `hasClaudeMdExternalIncludesWarningShown` becomes `hasAgentsMdExternalIncludesWarningShown` by the same rule.
- The same dialog sets it, at the same point, with the same choices, keys and effects. Its text takes [ADR 0003](0003-substitute-identity-in-root-help.md)'s identity substitution: `AGENTS.md` where it names `CLAUDE.md`, and Ryuzi where it names the comparator.
- Which imports need the approval, which load without it, their order and labels, and the silent drop when it is absent follow the comparator. Print mode never asks, as measured.

Rationale: the flag and the dialog decide which files outside the workspace reach the Provider, so they are part of ADR 0026's contract. Users moving from the comparator find the approval where they expect it, under Ryuzi's own file name and profile. Ryuzi never reads the comparator's `.claude.json` ([ADR 0001](0001-parity-contract.md)), so an approval given to the comparator does not carry over.

## Options not chosen

None recorded.

## Consequences

- The workspace-context ticket clears the approved and unapproved cases against `import-paths-and-cycles-print.json`, seeding `hasAgentsMdExternalIncludesApproved` where the fixture seeds the comparator's flag.
- Not measured: the dialog itself (its rows, choices, keys and when it appears), imports to outside the workspace from local or rules files, symbolic links, directories, non-`.md` targets and quoted paths. The workspace-context characterization is asked to record the dialog, and an implementation of it clears only against that fixture.
- ADR 0026's consequence on imports outside the working directory points here. The register's import row points here.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
