---
id: f02-terminal-interaction/03
type: story
title: "A key runs the action its context binds it to"
status: ready-for-agent
blocked_by: [02]
covers: [R57]
areas: [input/key-action-table]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: A key runs the action its context binds it to

## Outcome

The action table, the contexts and the first-match rule exist, with the reference's default keys for the actions of the Global, Chat, Composer and Autocomplete contexts, and a key pressed in a context runs at most one action, the focused context's first. Demo path: Press Meta+P in the Chat context and see the Model picker open, with nothing typed into the draft.

## Why

R57 is partial: Ryuzi parses a fixed set of keys with no action table, and most actions (among them Meta+P, Meta+T, Meta+O, Shift+Up and Shift+Down, Ctrl+T, Ctrl+X Ctrl+K and the Agents, Pane, Settings and Plugin contexts) have no key; `tests/fixtures/terminal/composer-model-key-120x40.json` is compared by no test. This ticket builds the action table, the contexts and the first-match rule, with the default keys of the Global, Chat, Composer and Autocomplete contexts. Ticket 04 adds the default keys of the other contexts. Spec: f02-terminal-interaction R57.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 02 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- What tickets 04, 05, 06, 07, 11, 12, 13, 25 build on, as this ticket's acceptance criteria state it.

## Acceptance criteria

- [ ] AC1 R57 (part): The action table, the contexts and the first-match rule exist, and every action of the Global, Chat, Composer and Autocomplete contexts in research/surface.md has the reference's default keys, with a key pressed in a context running at most one action, the focused context's first. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R57 in `ledger.md` has the state `partial` with the new test as proof, and its gap is reduced to the default keys of the other contexts (ticket 04). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: input/key-action-table.
Touches shared: none.
Out of scope: The default keys of the other contexts (04), the keybindings file (05) and the effect of an action whose subject is another family's.

## Hints (may be stale)

The reference binds its actions in the context blocks of chunk-z0vtgbmd.js; research/surface.md lists the 187 action names.

## Open questions

None.
