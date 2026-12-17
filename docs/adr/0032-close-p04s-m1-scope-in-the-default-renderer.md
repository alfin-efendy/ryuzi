# 0032. Close the command-and-mention discovery ticket's M1 scope in the comparator's default renderer

- Status: accepted
- Date: 2026-12-08
- Decided by: under owner delegation, as an owner ruling
- Kind: delivery scope. It changes no product behavior, so it is neither parity nor a deliberate difference. Every entry it moves out of M1 stays required for full parity.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D29 in the wave 7 report.

[ADR 0028](0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md) completes M1 once the command-and-mention discovery ticket is integrated, but does not say which entries. The command-and-mention discovery ticket's eight recorded entries are integrated at `219958a52c8e7c2fbb5ae152d305de3462b49396`. They rest on the command-discovery characterization fixtures that were on `main` before wave 7. The same merge brought the command-discovery characterization's wave 7 discovery fixtures (the command-discovery characterization, entries 33–39), and the command-and-mention discovery ticket was never compared with them (wave 7 report, finding 4).

## Decision

**The command-and-mention discovery ticket's M1 scope**, as [ADR 0030](0030-close-p03s-m1-scope-in-the-default-renderer.md) did for the draft-editing ticket, is its eight recorded entries and these command-discovery characterization wave 7 fixtures of the default (fullscreen) renderer:

- menu keys at [120x40](../../tests/fixtures/discovery/menu-keys-120x40.json) and [80x24](../../tests/fixtures/discovery/menu-keys-80x24.json), evidence `58b2db97-a7b8-4563-a674-0e0b96ce9fe3` (entry 36);
- @ list keys at [120x40](../../tests/fixtures/discovery/mention-keys-120x40.json) (`58b2db97-…`) and [80x24](../../tests/fixtures/discovery/mention-keys-80x24.json) (`48cf3cee-9df3-475a-a62b-b6adf3b0b202`) (entry 37);
- contributed commands at [120x40](../../tests/fixtures/discovery/contributed-commands-120x40.json) (`3278d8a6-d4ff-4ca5-8a4d-d602692c543d`) and [80x24](../../tests/fixtures/discovery/contributed-commands-80x24.json) (`48cf3cee-…`) (entry 38);
- the menu and @ list at [70x24](../../tests/fixtures/discovery/menu-and-mention-list-70x24.json), [60x20](../../tests/fixtures/discovery/menu-and-mention-list-60x20.json) and [40x20](../../tests/fixtures/discovery/menu-and-mention-list-40x20.json), evidence `886615d9-242a-4738-98b3-9cc071c25ed0` (entry 39);
- the @ list in a repository with commits at [80x24](../../tests/fixtures/discovery/mention-list-git-commits-80x24.json), evidence `43c5b924-c44d-453c-b6a5-bc19eee4b0ef` (entry 35);
- the run-directory dependence of the agent rows in [agents in @ mentions](../../tests/fixtures/discovery/agent-mentions-120x40.json) and [agent and resource mentions](../../tests/fixtures/discovery/agent-and-resource-mentions-120x40.json), evidence `17180a8e-1c4a-4563-89ec-f5dec817ec99` (entry 33): which rows the @ list shows, and where, in each run-directory form.

As with the draft-editing ticket, the command-and-mention discovery ticket clears these under seeded onboarding. Rows that belong to a later ticket stay masked or narrowed, as the command-and-mention discovery ticket's `Blocked by:` line and the command-and-mention discovery ticket's clearances assign them, and are cleared with that ticket. For example, the request that a submitted agent or resource mention sends stays with its own entry; the @ list's rows in both agent fixtures are M1.

**Moved to a later command-and-mention discovery cycle, tracked under the release-scope ticket (M7):** [the classic renderer's panels and submissions at 80x24](../../tests/fixtures/discovery/classic-renderer-panels-80x24.json), evidence `43c5b924-…` (entry 35). It joins the classic entries that ADR 0030 moved there.

command-discovery characterization wave 7 fixtures that this list does not name are not M1 either. The [warm-up marketplace record](../../tests/fixtures/discovery/warmup-marketplace-record-120x40.json) (entry 34) is observed, not compared. The command-discovery characterization's queued command-and-mention discovery items (hint and alias rows, the registry's tie order, and the list window, column and classic size rules) are measured later and cleared in a later command-and-mention discovery cycle.

Rationale: M1 gives development a usable shell (ADR 0028), and a user meets the default renderer first. The menu's and the @ list's keys, contributed commands and narrow layouts are part of that shell, and the run-directory dependence decides which rows a user sees in any real workspace. The classic renderer is reached only by a command or after a crash, so its panels do not change whether the shell can be used for development.

## Options not chosen

None recorded.

## Consequences

- The delivery map's M1 sentence and exit evidence name the command-and-mention discovery ticket's M1 scope. M1 stays In progress until a command-and-mention discovery cycle clears these fixtures and is integrated on `main`. The wave 7 report also recommends one parity run on the merged tree for the draft-editing ticket's and the command-and-mention discovery ticket's default-renderer entries and the offline provider-routing ticket's model label (finding 5).
- The command-and-mention discovery ticket records this scope, and the release-scope ticket tracks the classic panels.
- A command-and-mention discovery cycle that clears these fixtures may start now ([ADR 0029](0029-clear-a-ticket-on-its-own-prerequisites.md)): their contracts are on `main`, and the command-and-mention discovery ticket's predecessors are integrated. It also carries [ADR 0038](0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md)'s `/color` list.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
