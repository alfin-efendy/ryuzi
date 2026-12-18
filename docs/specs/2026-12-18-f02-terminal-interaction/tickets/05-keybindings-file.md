---
id: f02-terminal-interaction/05
type: story
title: "The keybindings file rebinds, unbinds and chords actions"
status: draft
blocked_by: [03, 04]
covers: [R58]
areas: [input/keybindings-file]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: The keybindings file rebinds, unbinds and chords actions

## Outcome

`/keybindings` creates the user's keybindings file from a template of the default keys and opens it in the editor. The file's blocks rebind, unbind (`null`) and chord actions per context. A rebinding, an unbinding and a chord in the file change what the keys do, the file is read again when it changes, and Ctrl+C and Ctrl+D keep their meaning. An invalid entry produces a diagnostic with the reference's wording. Demo path: run `/keybindings`, add `{"context": "Chat", "bindings": {"ctrl+g": null, "ctrl+e": "chat:externalEditor"}}` to the file it opens, press Ctrl+E and see the editor open, then press Ctrl+G and see nothing happen.

## Why

R58 is measured: Ryuzi reads no keybindings file and does nothing on `/keybindings`. The reference's behaviour of the command is recorded in `tests/fixtures/terminal/composer-tasks-key-and-keybindings-120x40.json`; its file loader is not recorded. Spec: f02-terminal-interaction R58.

## Interfaces

Consumes (exists at this ticket's base):
- The action table, its lookup, the chord rule with its 3-second timeout, and the way to attach an effect to an action (from 03).
- All contexts of the reference's default keys, which the template lists, and the reserved keys with their reasons (from 04).
- The Ctrl+G external editor, which starts the program named by `VISUAL` or `EDITOR` (existing, `apps/cli/src/adapters/input/tui/composer/editor_helpers.rs`).
Produces (exact, because no other ticket builds on it):
- The file `keybindings.json` in the profile directory, a JSON object with the keys `$schema`, `$docs` and `bindings`. `bindings` is an array of blocks `{"context": <name>, "bindings": {<key pattern>: <action name or null>}}`.
- The template: the keys `$schema`, `$docs` and `bindings`, written with two-space indentation and a final newline. `bindings` holds the default blocks of every context of the table in the table's order, except FeedbackSurvey, PermissionPrompt and SessionTabs (chunk-e0p5w7mr.js `a`). The effort actions `chat:increaseEffort` and `chat:decreaseEffort` are left out of the Chat block when the effort feature is off.
- The merge: the defaults first, then the file's entries in order, so that the last entry for a key in a context wins. An entry whose action is `null` removes the key's binding. An entry whose action is not an action of the table is ignored. An entry `command:<name>` is accepted only in the Chat context (chunk-xp3vtj82.js `L`, `Pn`).
- The diagnostics as a list of `{type, severity, message, suggestion}`, with the types `parse_error`, `invalid_context`, `invalid_action`, `duplicate` and `reserved`, and the messages of AC5.

## Acceptance criteria

- [ ] AC1 The reference's file behaviour is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`, at 120x40, with the keybindings file seeded by the harness's `prepare` and the editor stand-in of the existing recording. The recording covers: `/keybindings` with the file present; a Chat block `{"ctrl+g": null, "ctrl+e": "chat:externalEditor"}` and what Ctrl+G and Ctrl+E do (the editor log shows whether the editor ran); a Chat block `{"ctrl+s": null}` and what Ctrl+S does to a draft; a chord `ctrl+k ctrl+e` bound to `chat:externalEditor`, pressed within the window and after 3.5 seconds; a block with `ctrl+d` bound to another action, then Ctrl+D twice; and a file with each invalid entry of AC5. With `--debug-file {home}\debug.log` the recording also holds the lines the reference writes for them. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given no keybindings file, when `/keybindings` runs, then the file is created in the profile with the template, the editor starts on it, and the screen shows `  ⎿  Created {profile}\keybindings.json with template.` and `     Opened in your editor.` (the path is Ryuzi's profile path). The command is saved to the prompt history and sends no request. This equals `composer-tasks-key-and-keybindings-120x40.json`. Given the file exists, then the file is not changed and the text is `Opened <path> in your editor.` as the AC1 recording shows. Verify: AS2 test against the recording, and AS4 for the file after exit.
- [ ] AC3 Given the template as written, then it parses as JSON with the keys `$schema`, `$docs` and `bindings` in that order, and its `bindings` blocks equal the table's default blocks of the contexts listed in Interfaces. The reference's file is 10190 bytes (the recording); the byte length is not compared, because the reference's gates (voice, artifact, effort) decide it. Verify: unit test of the template.
- [ ] AC4 Given the AC1 files, when the keys of each case are pressed, then the keys do what the recording shows: a rebinding takes effect and an unbinding removes the action and the key then does what an unbound key does; a chord runs within the window and not after 3 seconds; Ctrl+C and Ctrl+D keep their meaning when bound to another action. A change to the file is read again without a restart. Verify: AS2 test against the recordings, and a unit test of the merge.
- [ ] AC5 Given each invalid entry, then the diagnostic has the type, severity and message of the reference: a file that is not an object with `bindings` ("keybindings.json must have a \"bindings\" array", suggestion `Use format: { "bindings": [ ... ] }`); `bindings` that is not an array (`"bindings" must be an array`); a block that is not an object (`Keybinding block N is not an object`); a block with no `context` or no `bindings` (`Keybinding block N missing "context" field`, `... missing "bindings" field`); an unknown context (`Unknown context "X"`, suggestion `Valid contexts: ...` with the context names); an action that is neither a string nor `null` (`Invalid action for "K": must be a string or null`); an unknown action (`Unknown action "A" for "K" in C — this binding is ignored`, with a suggestion of the nearest action name or the valid actions of its namespace); a command binding outside Chat (`Command binding "A" must be in "Chat" context, not "C"`); a key with an empty part (`Empty key part in "K"`); a duplicate key in one block or context (`Duplicate key "K" in C bindings`, `Duplicate binding "K" in C context`); and a reserved key (`"K" may not work: <reason>`, with the severity of the reference's list). The text is the reference's with no product name in it. Verify: unit test that feeds each invalid file and compares the full diagnostic list, and a test against the debug-log lines of the AC1 recording where the debug log exists.
- [ ] AC6 The ledger row of R58 in `ledger.md` has the state `delivered` when the diagnostics reach the debug log, and `partial` with the gap `the diagnostics are returned but not written to a debug log until f01-cli-and-print/24 lands` otherwise. Its proof names the new tests. `make docs-check` prints no failure and `make docs-index` leaves no change. Verify: review of the ledger row against the unit test of the diagnostics, and `make docs-check` and `make docs-index` run on the pull request.

## Test seam

Guards, true before the work and kept: the Ctrl+G external editor tests and the tests of tickets 03 and 04.

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40. The stand-in editor of the existing recording appends a marker and logs the path it opened. The file and the history are observed at AS4 through the profile after exit. The template, the merge and the diagnostics are a unit seam.

## Edge cases to pin

- A file that cannot be parsed shows the error `Couldn't read keybindings.json: <error>` as a diagnostic and leaves the defaults in force.
- A deleted file puts the defaults back.
- A file with a trailing marker after its final newline, as the stand-in editor leaves it, is still read as the editor's content.

## Scope

Owns: input/keybindings-file.
Touches shared: the slash command `/keybindings` (listed by F03; its menu row stays).
Out of scope: The default keys (03, 04). Writing the debug log (F01 R45, ticket 24 of that spec). The keybindings help skill, which is a hosted prompt.

## Hints (may be stale)

The reference's template is chunk-e0p5w7mr.js (`a`, `T`), its loader, validator and watcher are chunk-xp3vtj82.js (`Pn`, `Cn`, `$n`, `Ln`, `L`, `gn`, `GCd`), and its reserved keys are chunk-z0vtgbmd.js (`yit`, `qml`, `Yml`). The reference watches the file with a 500 ms stability threshold. The recording is `tests/fixtures/terminal/composer-tasks-key-and-keybindings-120x40.json`.

## Open questions

- The template's `$schema` and `$docs` values. The reference writes the schemastore address of its keybindings schema and the address of its documentation page. A value that names the comparator's schema or site is product identity (ADR 0003), and the owner has ruled that Ryuzi has no domain yet. The ticket cannot be built until the values (or the absence of the keys) are decided. Recommended: keep both keys, as the recording lists them, with an empty string as value.
- Where the diagnostics go. The reference writes them only to its debug log, which is F01's subject (R45, ticket 24 of that spec). Recommended: this ticket returns them and AC6 keeps the gap until that ticket lands.
