---
id: f02-terminal-interaction/05
type: story
title: "The keybindings file rebinds, unbinds and chords actions"
status: ready-for-agent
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
- The file `keybindings.json` in the profile directory, a JSON object with only `bindings`. `bindings` is an array of blocks `{"context": <name>, "bindings": {<key pattern>: <action name or null>}}`.
- The template has only `bindings`, written with two-space indentation and a final newline. `bindings` holds the default blocks of every context of the table in the table's order, except FeedbackSurvey, PermissionPrompt and SessionTabs (chunk-e0p5w7mr.js `a`). The effort actions `chat:increaseEffort` and `chat:decreaseEffort` are left out of the Chat block when the effort feature is off.
- The merge: the defaults first, then the file's entries in order, so that the last entry for a key in a context wins. An entry whose action is `null` removes the key's binding. An entry whose action is not an action of the table is ignored. An entry `command:<name>` is accepted only in the Chat context (chunk-xp3vtj82.js `L`, `Pn`).
- The diagnostics as a list of `{type, severity, message, suggestion}`, with the types `parse_error`, `invalid_context`, `invalid_action`, `duplicate` and `reserved`, and the messages of AC5.

## Acceptance criteria

- [ ] AC1 Record `keybindings-file-120x40.json` through the stock harness with `prepare` and the stand-in editor. Capture the generated file, a second opening, a live edit and deletion. Test the demo binding, `{"ctrl+s": null}`, and `ctrl+k ctrl+e` bound to `chat:externalEditor` within the window and after 3.5 seconds. Rebind Ctrl+C and Ctrl+D and try each twice. For each invalid entry below, keep the screen and reference lines from `--debug-file {home}\debug.log`. Name the two template omissions and any source-only branches in `coverage`. The recording wins. Verify: inspect the build 2.1.337 fixture, editor log, draft and steps.
- [ ] AC2 Given no keybindings file, when `/keybindings` runs, then the file is created in the profile with the template, the editor starts on it, and the screen shows `  ⎿  Created {profile}\keybindings.json with template.` and `     Opened in your editor.` (the path is Ryuzi's profile path). The command is saved to the prompt history and sends no request. This equals `composer-tasks-key-and-keybindings-120x40.json`. Given the file exists, then the file is not changed and the text is `Opened <path> in your editor.` as the AC1 recording shows. Verify: AS2 test against the recording, and AS4 for the file after exit.
- [ ] AC3 Given the template as written, then it parses as JSON with only `bindings`, and its `bindings` blocks equal the table's default blocks of the contexts listed in Interfaces. Until Ryuzi has addresses of its own, omit `$schema` and `$docs` (D14, ADR 0003). Accept and ignore either key or both on read. Verify: compare parsed defaults and effective bindings with each combination of keys.
- [ ] AC4 Match the recorded key effects on load, live edit and deletion. The last mapping wins, `null` unbinds the action and the chord expires after 3 seconds (03). Ctrl+C and Ctrl+D keep their meanings. Verify: AS2 checks the keys and the editor log. Unit tests cover merge order.
- [ ] AC5 Return the complete diagnostics for each invalid input, including severity and suggestion. Show them only where AC1 shows them to a person. Verify: compare the returned lists with the diagnostic cases below and recorded log lines. Compare visible rows or their absence at AS2.
- [ ] AC6 Keep R58 `partial` with the new tests, the temporary omission of `$schema` and `$docs` and the missing interactive debug output. Writing diagnostics to the debug log waits for integration with f01-cli-and-print/24 (R45). Verify: inspect the gap, regenerate the index and run `make docs-check`.

## Test seam

Guards, true before the work and kept: the Ctrl+G external editor tests and the tests of tickets 03 and 04.

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40. The stand-in editor of the existing recording appends a marker and logs the path it opened. The file and the history are observed at AS4 through the profile after exit. The template, the merge and the diagnostics are a unit seam.

## Edge cases to pin

Use these invalid inputs and diagnostics from chunk-xp3vtj82.js `Cn` and `Pn`.

- a file that is not an object with `bindings` ("keybindings.json must have a \"bindings\" array", suggestion `Use format: { "bindings": [ ... ] }`).
- `bindings` that is not an array (`"bindings" must be an array`).
- a block that is not an object (`Keybinding block N is not an object`).
- a block with no `context` or no `bindings` (`Keybinding block N missing "context" field`, `... missing "bindings" field`).
- an unknown context (`Unknown context "X"`, suggestion `Valid contexts: ...` with the context names).
- an action that is neither a string nor `null` (`Invalid action for "K": must be a string or null`).
- an unknown action (`Unknown action "A" for "K" in C — this binding is ignored`, with a suggestion of the nearest action name or the valid actions of its namespace).
- a command binding outside Chat (`Command binding "A" must be in "Chat" context, not "C"`).
- a key with an empty part (`Empty key part in "K"`).
- a duplicate key in one block or context (`Duplicate key "K" in C bindings`, `Duplicate binding "K" in C context`).
- a reserved key (`"K" may not work: <reason>`, with the severity of the reference's list).

Also check the watcher and editor.

- A file that cannot be parsed shows the error `Couldn't read keybindings.json: <error>` as a diagnostic and leaves the defaults in force.
- A deleted file puts the defaults back.
- Include the stand-in editor’s trailing marker in the malformed-file cases.

## Scope

Owns: input/keybindings-file.
Touches shared: the slash command `/keybindings` (listed by F03; its menu row stays).
Out of scope: The default keys (03, 04). Writing the debug log (F01 R45, ticket 24 of that spec). The keybindings help skill, which is a hosted prompt.

## Hints (may be stale)

The reference's template is chunk-e0p5w7mr.js (`a`, `T`), its loader, validator and watcher are chunk-xp3vtj82.js (`Pn`, `Cn`, `$n`, `Ln`, `L`, `gn`, `GCd`), and its reserved keys are chunk-z0vtgbmd.js (`yit`, `qml`, `Yml`). The reference watches the file with a 500 ms stability threshold. The recording is `tests/fixtures/terminal/composer-tasks-key-and-keybindings-120x40.json`.

## Open questions

None.
