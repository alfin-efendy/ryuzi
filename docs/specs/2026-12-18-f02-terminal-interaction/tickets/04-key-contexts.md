---
id: f02-terminal-interaction/04
type: story
title: "Every other context has the reference's default keys"
status: ready-for-agent
blocked_by: [03]
covers: [R57]
areas: [input/key-contexts]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Every other context has the reference's default keys

## Outcome

Every action of research/surface.md in the Transcript, Footer, Agents, Pane, Settings and Plugin contexts has the reference's default keys, and a key pressed in a context runs at most one action, the focused context's first. Demo path: Press the default key of an action of the Transcript, Footer, Agents, Pane, Settings and Plugin contexts and see the action run.

## Why

R57 is partial: Ryuzi parses a fixed set of keys with no action table, and most actions (among them Meta+P, Meta+T, Meta+O, Shift+Up and Shift+Down, Ctrl+T, Ctrl+X Ctrl+K and the Agents, Pane, Settings and Plugin contexts) have no key; `tests/fixtures/terminal/composer-model-key-120x40.json` is compared by no test. Ticket 03 builds the action table; this ticket fills the contexts it left out, so that every action of research/surface.md has its default keys. Spec: f02-terminal-interaction R57.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- What tickets 24, 26, 32 build on, as this ticket's acceptance criteria state it.

## Acceptance criteria

- [ ] AC1 R57 (rest): Every action of research/surface.md in the Transcript, Footer, Agents, Pane, Settings and Plugin contexts has the reference's default keys in its context, and a key pressed there runs at most one action, the focused context's first. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R57 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: input/key-contexts.
Touches shared: none.
Out of scope: The Global, Chat, Composer and Autocomplete contexts (03) and the effect of an action whose subject is another family's.

## Hints (may be stale)

research/surface.md lists each action with its context.

## Open questions

None.
