---
id: docs-restructure-parity-audit/42
type: task
title: "Rewrite the instruction files, add ADR 0070 and remove the old documentation folders"
status: ready-for-agent
blocked_by: [01, 06, 22, 23, 24, 40, 41]
covers: [R1, R16, R20, R21, R22, R26]
areas: [instruction-files, adr-0070]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: Rewrite the instruction files, add ADR 0070 and remove the old documentation folders

## Outcome

`AGENTS.md` is the only instruction file and points agents at `docs/specs/`. ADR 0070 records the move to specs and ledgers. `docs/` holds only `adr/` and `specs/`. Demo path: `git ls-files docs CLAUDE.md GEMINI.md` lists only files under `docs/adr/` and `docs/specs/`.

## Why

The cutover of the documentation. Spec: docs-restructure-parity-audit R1, R16, R20, R21, R22, R26.

## Interfaces

Consumes (exists at this ticket's base):
- `docs/specs/<date>-product-parity/` (from 01)
- `docs/adr/0011-tools-clearances-records-and-raw-captures.md` in the new form, with `Amended by: none` unless its old text names an amendment. (from 22)
- `docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md` in the new form, with `Superseded by: none`. (from 23)
Produces: nothing another ticket builds against; 43 verifies the result.

## Acceptance criteria

- [ ] AC1 `docs/plans/`, `docs/agents/`, `CLAUDE.md` and `GEMINI.md` are deleted, and `docs/` holds only `adr/` and `specs/`. Verify: `git ls-files docs CLAUDE.md GEMINI.md`.
- [ ] AC2 The "Agent skills" section of `AGENTS.md` points at `docs/specs/`, the `meditap-dev` skills and `make docs-check`, and states the ledger update rule of R16. `AGENTS.md` holds the content of `docs/agents/domain.md`. Verify: review of the diff.
- [ ] AC3 The documentation paragraph of `CONTRIBUTING.md` names `docs/adr/` and `docs/specs/`. Verify: review of the diff.
- [ ] AC4 ADR 0070 exists in the ADR form. ADR 0029's `Status` reads `superseded by 0070`, and ADR 0011's `Amended by` names 0070. Verify: `make docs-check` prints no failure of check 5.
- [ ] AC5 Each ADR candidate that 01 named exists as an ADR from `0071` on, or the change's description says that 01 named none. Verify: review.
- [ ] AC6 `make docs-check` prints no failure of check 4 or check 6 for `AGENTS.md`, `CONTRIBUTING.md` and ADRs 0011, 0029 and 0070. Verify: the command's output.

## Test seam

`make docs-check`. The full suite runs in 43.

## Scope

Owns: instruction-files, adr-0070.
Touches shared: ADRs 0011 and 0029 (one line each).
Out of scope: `GLOSSARY.md`, unless a domain term changes (spec D26).

## Hints (may be stale)

- The reference loads `AGENTS.md` as project instructions when a project has no `CLAUDE.md` (`chunk-s73cn1e7.js`). Whether the Antigravity CLI reads `AGENTS.md` without `GEMINI.md` is not verified: say so in the change's description.

## Open questions

None.
