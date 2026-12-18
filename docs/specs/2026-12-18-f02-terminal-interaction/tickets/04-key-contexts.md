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

The action table of ticket 03 also holds the default keys of every other context of the reference, and a key still runs at most one action, the focused context's first. Those contexts are all that the reference's table `g8` holds besides the six of ticket 03: among them Transcript, Footer, Scroll, Help, Confirmation, Tabs, HeldMessage, ThemePicker, Settings, Select, Plugin, Agents, Pane, PaneField, DiffPanel, DiffDialog, FeedbackSurvey, PermissionPrompt, AbovePrompt, AbovePromptInput, AbovePromptSelect, ModelPicker and EffortSlider. Demo path: open the detailed transcript with Ctrl+O, press Ctrl+E twice and then `q`, and see the transcript show everything, hide it and close with the draft kept.

## Why

R57 is partial: the shell parses a fixed set of keys with no action table, and most actions have no key. Ticket 03 builds the table with the Global, Chat, Autocomplete, HistorySearch, Attachments and Task contexts. This ticket adds the rest, so that every action of research/surface.md has its default keys. Tickets 24, 26 and 32 consume the Transcript, Scroll and Footer keys. Spec: f02-terminal-interaction R57 and its note that the effect of an action of another family stays with that family.

## Interfaces

Consumes (exists at this ticket's base):
- The action table, its lookup, the chord rule and the way to attach an effect to an action (from 03).
- The code that the detailed transcript and the menus run on their keys today, which the table routes to (existing).
Produces (exact, because 05, 24, 26 and 32 build on it):
- Every context block of `g8` in chunk-z0vtgbmd.js that ticket 03 does not hold, with its bindings exactly as the reference lists them, and the action names `<context>:<action>`. Among them:
  - Transcript: `transcript:toggleShowAll` bound to `ctrl+e`; `transcript:exit` bound to `ctrl+c`, `escape` and `q`; and the scroll keys `ctrl+u`, `ctrl+d`, `ctrl+b`, `ctrl+f`, `ctrl+n`, `ctrl+p`, `g`, `shift+g`, `j`, `k`, `space`, `b`, `up`, `down`, `home` and `end`. Those scroll keys run the actions `scroll:lineUp`, `scroll:lineDown`, `scroll:halfPageUp`, `scroll:halfPageDown`, `scroll:fullPageUp`, `scroll:fullPageDown`, `scroll:top` and `scroll:bottom`.
  - Footer: `footer:up` bound to `up` and `ctrl+p`; `footer:down` bound to `down` and `ctrl+n`; `footer:next` bound to `right`; `footer:previous` bound to `left`; `footer:openSelected` bound to `enter`; `footer:clearSelection` bound to `escape`; `footer:close` bound to `x`.
  - Scroll: `scroll:pageUp` bound to `pageup`; `scroll:pageDown` bound to `pagedown`; `scroll:lineUp` bound to `wheelup`; `scroll:lineDown` bound to `wheeldown`; `scroll:top` bound to `ctrl+home`; `scroll:bottom` bound to `ctrl+end`; `selection:copy` bound to `ctrl+shift+c` and `cmd+c`; `selection:extendLeft`, `selection:extendRight`, `selection:extendUp`, `selection:extendDown`, `selection:extendLineStart` and `selection:extendLineEnd` bound to `shift+left`, `shift+right`, `shift+up`, `shift+down`, `shift+home` and `shift+end`.
  - Confirmation, Tabs, Help, HeldMessage and ThemePicker as `g8` lists them; `confirm:cycleMode` is bound to the same key as `chat:cycleMode`.
- The keys that the reference refuses to rebind, as data with their reason and severity, for ticket 05 to check against (chunk-z0vtgbmd.js `yit`, `qml`, `Yml`): the errors `ctrl+c`, `ctrl+d`, `ctrl+m`, `ctrl+[`, `ctrl+i`, `ctrl+h`, `capslock` and `ctrl+\`, the warning `ctrl+z`, and on macOS the errors `cmd+v`, `cmd+x`, `cmd+q`, `cmd+w`, `cmd+tab` and `cmd+space`. The reason strings are the reference's, with no product name in them.

## Acceptance criteria

- [ ] AC1 Given the table, then for each context of `g8` that ticket 03 does not hold, its bindings are exactly the entries `g8` lists for it. Verify: unit test of the table that lists the context, key pattern and action of every entry, and fails on a missing, extra or changed entry.
- [ ] AC2 Given the contexts Transcript and Chat both focused, when the key is Ctrl+C, then `transcript:exit` is the action found and not `app:interrupt`. Given Footer focused and a key that Chat also binds (`up`), then `footer:up` is found. Given a key that two focused contexts bind, then the lookup returns one action. Verify: unit test of the lookup.
- [ ] AC3 Given a draft and the detailed transcript open (Ctrl+O), when Ctrl+E is pressed, then the transcript shows everything, and when it is pressed again, then it hides it. When Esc, `q` or Ctrl+C is pressed, then the transcript closes and the draft is kept. This equals `tests/fixtures/settings/settings-key-order-and-detailed-view-120x40.json`. The existing tests `ctrl_c_leaves_the_detailed_view_and_keeps_the_draft` and `ctrl_d_and_a_paste_leave_the_detailed_view_unchanged` in `apps/cli/src/adapters/input/tui/tests/panel.rs` keep passing. Verify: AS2 test against that fixture at 120x40, and the two existing tests.
- [ ] AC4 Given a key whose bound action has no effect yet (`agents:find` on Ctrl+F with no Agents view), when the key is pressed in the composer, then the draft and the screen are as they are before this ticket. Verify: unit test of the dispatch with the table installed.
- [ ] AC5 The ledger row of R57 in `ledger.md` reads state `delivered`. Its proof names the table and lookup tests of tickets 03 and 04. Its gap is empty, or it lists the actions whose effect is another family's subject and has no code yet. Verify: read the row; `make docs-check` prints no failure; `make docs-index` leaves no change.

## Test seam

Guards, true before the work and kept: the two `panel.rs` tests of AC3, and the tests of ticket 03.

The table is a unit seam, a pure function of the focused contexts and a decoded key. The detailed transcript is AS2 of the root spec: keys observed through terminal cells and the cursor, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40, the size the harness records. A context whose screen the shell does not have (Agents, Pane, DiffDialog, Settings) is checked at the unit seam only; its screen is another family's.

## Edge cases to pin

- `escape` and `ctrl+c` are bound in several contexts. The focused one wins, and an unfocused one does nothing.
- A key of a context with no screen yet does not type into the draft: it reaches today's handler.

## Scope

Owns: input/key-contexts.
Touches shared: none.
Out of scope: The six contexts of ticket 03. The keybindings file (05). The effect of an action whose subject is another family's (the diff dialog, the plugin dialog, the agents view). The Global entry `app:openArtifact` on `ctrl+]` (R69) and the Chat entry `voice:pushToTalk` on `space` (R68).

## Hints (may be stale)

The reference's context blocks are `g8` in chunk-z0vtgbmd.js and its context names are `R8t`. research/surface.md lists each action with its context.

## Open questions

None.
