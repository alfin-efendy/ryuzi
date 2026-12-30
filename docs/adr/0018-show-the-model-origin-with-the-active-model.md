# 0018. Deliver the model origin display with the Active Model, in M2

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: parity, delivered in M2 instead of M1; the entry moves from the trust dialog work to the offline routing work.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The [model origin display](../../tests/fixtures/terminal/model-origin-display.json) (evidence `f5ede7c0-32b8-426b-91ee-f703951bfcf0`) gives the user, project and local settings files conflicting `model` values. On the comparator, header row 2 shows the effective model's catalog label and a billing label (`{logo} Opus 4.6 · {billingLabel}`). With the origin notice alone, it appears on row 5. When the project file supplies the model and the auto-mode notice occupies rows 5 through 8, row 9 reads `1 more notice hidden (ctrl+o to expand)`, and Ctrl+O shows `Using Opus 4.6 (from .claude\settings.json) · /model`. With [`--model`](../../tests/fixtures/selection/launch-model-flag-120x40.json) or [`ANTHROPIC_MODEL`](../../tests/fixtures/selection/env-model-120x40.json) the notice is not shown.

The trust dialog work delivered entries 1–6 on `p02/w4-ratatui-shell-and-trust` and narrowed entry 7, this display, out of its cycle. In both runs of the parity check (evidence `08de7ec7-fd9d-4339-90b3-f176ddf26297`) the 26 pairs for entries 1–6 matched and the 2 model-origin pairs differed. Ryuzi has no Active Model before M2. Under [ADR 0001](0001-parity-contract.md) Model IDs come from Provider catalogs, and an ambiguous bare ID fails without dispatch, so a bare `model` in a settings file names no destination yet. The billing label needs Provider access. Ticket 17 had a single Delivery box that bundled this display with the trust prompt, so the trust dialog work could not complete in M1, and M2 cannot open before M1 is complete.

## Decision

- Entry 7 of the trust dialog work leaves that work and M1: the effective model on header row 2, the origin notice row and the Ctrl+O view. The offline routing work delivers it in M2. The offline routing work is the ticket that introduces the Active Model, through `/login`, `/model` and `--model`.
- The trust dialog work's M1 scope is entries 1–6 plus trust inherited from an accepted folder or repository root. Entries 1–6 are the Ratatui shell, the trust dialog at 120x40 and at 80x24, declining trust, trust across two workspaces and the invalid project settings dialog. The inherited trust is measured in the [child folder](../../tests/fixtures/terminal/trust-child-folder.json) and [repository subfolder](../../tests/fixtures/terminal/trust-git-subfolder-and-home.json) fixtures. Once these pass and are integrated, the trust dialog work is complete for M1.
- Ticket 17's Delivery box is split to match.

Rationale: the display tells the user which Model handles the next request and where that choice came from. Before M2 Ryuzi has no such Model. A partial M1 form, the settings ID shown unchanged, would show a value that no request uses yet. Moving the entry keeps M1 closable, and puts the display next to the selection rules it reports.

## Options not chosen

None recorded.

## Consequences

- The billing label beside the header's model label needs Provider access, so it moves with this entry.
- Ryuzi shows the Active Model's ID unchanged (ADR 0001) where the comparator shows a catalog label, and the origin notice names Ryuzi's project file `.ryuzi/settings.json` ([ADR 0005](0005-project-settings-under-ryuzi-directory.md)). The label wording is fixed by the offline routing work's clearance.
- The fixture's `/status` and `/config` rows are delivered by the entries that deliver those commands. Its `/model` rows are the offline routing work's.
- The other candidates of the trust dialog work named in the wave 4 report are outside the scope that completes the trust dialog work for M1, and each needs its own scoped cycle: fresh-profile onboarding ([ADR 0021](0021-no-start-up-reachability-check.md)), print-mode untrusted values ([ADR 0006](0006-ignore-untrusted-routing-settings-in-print-mode.md)) and settings schema errors.
- The offline routing work's prerequisites are unchanged: it still requires M1 and the F04–F05 contracts. Its contract tracks gain the settings and policy run for this entry.

## Evidence

Source: D16 in the wave 4 report.
