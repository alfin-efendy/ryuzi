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

A key typed in the shell is looked up in an action table by the focused contexts, and it runs at most one action. The table holds the reference's default bindings of six contexts: Global, Chat, Autocomplete, HistorySearch, Attachments and Task. A chord such as `ctrl+x ctrl+k` waits 3 seconds for its next key. Demo path: write `ESC p` (Meta+P) in one write in the composer and see the Model picker open with the draft empty. Then write Ctrl+X, wait 3.5 seconds and read the notice that the chord was cancelled.

## Why

R57 is partial: the shell matches a fixed set of keys with no action table, and most actions (among them Meta+P, Meta+T, Meta+O, Shift+Up and Shift+Down, Ctrl+T and Ctrl+X Ctrl+K) have no key. `tests/fixtures/terminal/composer-model-key-120x40.json` is compared by no test. This ticket builds the table, the first-match rule and the chords, with the contexts that the composer tickets (06, 07, 09, 11, 12, 13, 25) need. Ticket 04 adds the other contexts. Spec: f02-terminal-interaction R57, decisions D1 to D3.

## Interfaces

Consumes (exists at this ticket's base):
- A decoded key with its name and the modifier flags `ctrl`, `meta`, `shift` and `super` (from 02).
- The code of the Model picker that `/model` opens, the history walk, the external editor on Ctrl+G, the Ctrl+C and Ctrl+D exit, Esc, and the queued-message keys (existing). An action of this ticket whose effect exists runs that code.
Produces (exact, because 04, 05 and the tickets of the composer build on it):
- A table of the reference's context blocks (chunk-z0vtgbmd.js, `g8`). A binding is a key pattern written as the reference writes it (`ctrl+x ctrl+k`, `meta+p`, `shift+tab`; a space separates the keys of a chord) and an action written `<context>:<action>` with a lowercase context (spec D3).
- The decoded `super` modifier, carried through the table lookup so that `cmd+k` can match.
- The six contexts of this ticket and their bindings, each written as an action bound to its keys:
  - Global: `app:interrupt` bound to `ctrl+c`; `app:exit` bound to `ctrl+d`; `app:toggleTodos` bound to `ctrl+t`; `app:toggleTranscript` bound to `ctrl+o`; `app:toggleBrief` bound to `ctrl+shift+b`; `history:search` bound to `ctrl+r`; `app:diffFileListUp` bound to `ctrl+up` and `meta+up`; `app:diffFileListDown` bound to `ctrl+down` and `meta+down`.
  - Chat: `chat:cancel` bound to `escape`; `chat:clearInput` bound to `ctrl+l`; `chat:clearScreen` bound to `cmd+k`; `chat:killAgents` bound to `ctrl+x ctrl+k`; `chat:cycleMode` bound to `shift+tab`; `chat:modelPicker` bound to `meta+p`; `chat:increaseEffort` bound to `ctrl+x ctrl+=`, `ctrl+x =` and `shift+up`; `chat:decreaseEffort` bound to `ctrl+x ctrl+-`, `ctrl+x ctrl+_`, `ctrl+x -` and `shift+down`; `chat:fastMode` bound to `meta+o`; `chat:defaultToNewerModel` bound to `ctrl+y`; `chat:thinkingToggle` bound to `meta+t`; `chat:workflowKeywordToggle` bound to `meta+w`; `chat:submit` bound to `enter`; `chat:queueSubmit` bound to `ctrl+x enter`; `chat:sendNow` bound to `ctrl+x ctrl+s` and `ctrl+enter`; `chat:newline` bound to `ctrl+j`; `history:previous` bound to `up`; `history:next` bound to `down`; `chat:undo` bound to `ctrl+_`, `ctrl+-`, `ctrl+shift+-` and `ctrl+shift+_`; `chat:externalEditor` bound to `ctrl+x ctrl+e` and `ctrl+g`; `abovePrompt:toggle` bound to `ctrl+x ctrl+a`; `abovePrompt:focus` bound to `ctrl+x tab`; `chat:stash` bound to `ctrl+s`; `chat:imagePaste` bound to `alt+v` on Windows and WSL, to `ctrl+v` on other systems, and also to `ctrl+v` on WSL.
  - Autocomplete: `autocomplete:accept` bound to `tab`; `autocomplete:dismiss` bound to `escape`; `autocomplete:previous` bound to `up`; `autocomplete:next` bound to `down`.
  - HistorySearch: `historySearch:next` bound to `ctrl+r`; `historySearch:accept` bound to `escape` and `tab`; `historySearch:cancel` bound to `ctrl+c`; `historySearch:execute` bound to `enter`; `historySearch:cycleScope` bound to `ctrl+s`.
  - Attachments: `attachments:next` bound to `right`; `attachments:previous` bound to `left`; `attachments:remove` bound to `backspace` and `delete`; `attachments:exit` bound to `down` and `escape`.
  - Task: `task:background` bound to `ctrl+x ctrl+b` and `ctrl+b`.
- A lookup: given the focused contexts and a key, it returns at most one action. The contexts are tried in this order: Autocomplete, HistorySearch, Attachments and Task, then Chat, then Global. A later context is tried only when no earlier one binds the key.
- A way to attach an effect to an action name. A key whose bound action has no effect attached goes on to the handler it reaches today, as in the reference (chunk-b91r404j.js: a matched action with no registered handler falls back to the key's own handler).
- A chord that matches a prefix of a binding is pending. It completes on the next key, and it is cancelled when no key follows within 3 seconds or when the next key matches no binding of the chord (chunk-b91r404j.js: `Ue` is 3000).

## Acceptance criteria

- [ ] AC1 The reference's chord behaviour is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. The recording covers: Ctrl+X, then 3.5 seconds of silence (what is drawn, and for how long); Ctrl+X, then Ctrl+K within the window; Ctrl+X, then a key that no chord uses (`z`), then what the draft holds. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the table, then for each of the six contexts its bindings are exactly the list in Interfaces, which is what `g8` holds for that context (chunk-z0vtgbmd.js). The entries `voice:pushToTalk` on `space` (R68) and `app:openArtifact` on `ctrl+]` (R69) are left out, so a Space types a space and Ctrl+] does nothing. `chat:cycleMode` is `shift+tab` (the reference binds `meta+m` only on a Windows runtime without VT input, chunk-z0vtgbmd.js `b` and `d`; the recording of AC1 and `tests/fixtures/terminal/shortcuts-panel-120x40.json` show `shift+tab`). Verify: unit test of the table that lists the context, key pattern and action of every entry and fails on a missing, extra or changed entry.
- [ ] AC3 Given the contexts Autocomplete and Chat both focused, when the key is Esc, then only `autocomplete:dismiss` runs and `chat:cancel` does not. Given the contexts HistorySearch and Global, when the key is Ctrl+R, then the lookup returns `historySearch:next` and not `history:search`. Given any key bound by two focused contexts, then the lookup returns one action. Verify: unit test of the lookup.
- [ ] AC4 Given the recording of AC1, when the pseudo-console test sends the same keys at 120x40, then the rows, the notice text and its duration equal the recording's, with the chord named as the recording names it. Verify: AS2 test.
- [ ] AC5 Given `tests/fixtures/terminal/composer-model-key-120x40.json`, when `ESC p` is written in one write, then a Model picker opens and the draft is empty; and when the named key Alt+P is sent as a win32-input-mode record with character code 80 (Alt+Shift+P), then no picker opens. After Down and Esc the draft is empty and the settings are unchanged. The picker's own rows are Ryuzi's and are not compared. Verify: AS2 test with the fixture's two runs.
- [ ] AC6 The ledger row of R57 in `ledger.md` reads state `partial`, names the new tests in its proof, and its gap is reduced to the default keys of the contexts of ticket 04 and the effects that other families own. Verify: read the row; `make docs-check` prints no failure; `make docs-index` leaves no change.

## Test seam

Guards, true before the work and kept: a key whose action has no effect yet still reaches today's handler (Ctrl+Y still pastes the deleted text, an unknown Meta key is still ignored); `measured_keys` and `other_keys_keep_their_handlers_and_detailed_view_owns_its_keys` in tests/shortcuts.rs, and the tests of the Esc hold, the history walk, Ctrl+G and the double Ctrl+C.

The table and the lookup are a unit seam: a pure function of the focused contexts and a decoded key. The keys that draw something are AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40, the size the harness records.

## Edge cases to pin

- A second Ctrl+X cancels a pending `ctrl+x` chord and does not start another (the existing parser already does this for Ctrl+X Ctrl+S).
- A chord that completes after 3 seconds does not run.
- The key `escape` is bound in Chat and in Autocomplete: the focused menu wins.

## Scope

Owns: input/key-action-table.
Touches shared: the key handler of the composer (the existing dispatch is routed through the lookup).
Out of scope: The default keys of the other contexts (04), the keybindings file (05), and the effect of an action whose subject is another family's. Where that code does not exist, the action does nothing and the ledger row of R57 keeps the gap.

## Hints (may be stale)

The reference binds its actions in the context blocks `g8` of chunk-z0vtgbmd.js, and names its 32 contexts in `R8t`. There is no `Composer` context: the draft's keys are the Chat context's. The chord handling is in chunk-b91r404j.js. The existing tests are under `apps/cli/src/adapters/input/tui/tests/shortcuts.rs`.

## Open questions

None.
