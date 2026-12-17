# 0005. Keep project settings and contributions under .ryuzi/

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: parity, with identity substitution.
- Deviates from reference: yes: project settings and contributions live under .ryuzi/
- Spec: f09/R1
- Amends: none
- Amended by: 0026
- Superseded by: none

## Context

The comparator reads project settings from `.claude/settings.json` and `.claude/settings.local.json` ([model precedence](../../tests/fixtures/settings/model-precedence-print.json)). It collects `.claude` rules, skills, commands and agents from the workspace and every directory above it, up to home ([register](../specs/2026-12-17-product-parity/research/register.md#from-inventory-to-verified-behavior)), and it reads `CLAUDE.md` and `CLAUDE.local.md`. The [parity decision](0001-parity-contract.md) names only the global data directory and makes `AGENTS.md` the only project instruction file.

## Decision

Project settings are `.ryuzi/settings.json` and `.ryuzi/settings.local.json`. Project commands, agents and skills live under `.ryuzi/`, mirroring `.claude/`. Project instructions come only from `AGENTS.md` (ADR 0001).

## Options not chosen

None recorded.

## Consequences

- Precedence, discovery above the workspace and trust follow the comparator's measured rules for `.claude/`, with the directory name substituted. The global git ignore entry is `**/.ryuzi/settings.local.json` ([ADR 0004](0004-own-profile-and-environment-namespace.md)).
- Instruction sources other than `AGENTS.md` (`CLAUDE.md`, `CLAUDE.local.md` and `.claude/rules/`) have no `.ryuzi/` counterpart. Amended by [ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md): Ryuzi reads `AGENTS.local.md`, `.ryuzi/AGENTS.md` and `.ryuzi/rules/` where the comparator reads `CLAUDE.local.md`, `.claude/CLAUDE.md` and `.claude/rules/`, and never reads the `CLAUDE` names.
- Text that names the project file, such as the trust dialog's "Trusting this folder loads .claude/settings.json" and the untrusted allow-rule notice, names `.ryuzi/settings.json` instead.
- Ryuzi never reads `.claude/` (ADR 0001).

## Evidence

Source: D3 in the wave 1 and wave 2 reports.
