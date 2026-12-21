---
id: f02-terminal-interaction/82
type: story
title: "Use the bindings profile for question answers and paste hints"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [input/question-profiles]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 82: Use the bindings profile for question answers and paste hints

## Outcome

Demo path: Open Other in AskUserQuestion, paste two images with a new shortcut, move between them and remove one. Compare the hints with the shortcuts that work.

## Why

The dialog and empty-clipboard notice consult defaults even when the profile changes the action. Spec: f02-terminal-interaction R58.

## Interfaces

Consumes (exists at this ticket's base):
- The profile and chord resolver, Other and its image selection, `question-attachments-120x40.json` `expected.cases` and the synthetic clipboard of `image-paste-120x40.json`.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `question-bindings-120x40.json` first in fullscreen with a mock single-choice question and Other. Compare the default profile with Select Down and Esc moved to Ctrl+P and Ctrl+U, and Chat Alt+V moved to Ctrl+K Ctrl+E. Move Attachments Left, Right, Delete and Esc to Ctrl+P, Ctrl+N, Ctrl+W and Ctrl+U respectively. Unbind each original and try both keys. Paste two distinct images, press Down, navigate, remove, leave selection and submit. In the composer repeat paste with an empty clipboard. Bind Alt+V and Ctrl+K Ctrl+E to paste, then shadow the chord and finally unbind both. Verify: save the profile, key sequences, focus, cursor, hints, notice or absence, answer and next request. Use source for a notice that no bound key can trigger.
- [ ] AC2 Resolve Select in the question and Chat `chat:imagePaste` at the focused text input through the active profile. `chunk-b91r404j.js` `Ax` and `avt` install the bindings. `chunk-mj5w9p1s.js` supplies the Select handler for `bt` and the Chat handler in `svt`. Verify: replay AC1 including cancellation, a completed chord and an expired chord. Check that no consumed press also edits the main draft or dismisses its caller.
- [ ] AC3 Resolve Attachments actions and their hints from that profile. In `chunk-mj5w9p1s.js` `svt` registers next, previous, remove and exit and names actions in the hints. Verify: compare AC1 at both ends and after the last removal. Test overlapping Select cancellation and attachment exit. Check image order, text and media types in the submitted answer.
- [ ] AC4 Show the last surviving shortcut for the empty-clipboard notice. `chunk-xp3vtj82.js` `yan` skips shadowed chords. `chunk-qzyq0dqz.js` `_w` returns an empty string for unbound and the caller’s fallback for unknown. The `no image in clipboard` call in `chunk-7efwbsvy.js` supplies `ctrl+v`. Verify: compare AC1 and table-test all three results, including a live edit and deletion.
- [ ] AC5 Remove the test-only `Composer::bindings` override. Verify: `dialog_cancellation_follows_confirmation_bindings` loads a temporary `keybindings.json` through `Profile::open`, still checks Esc and the replacement key, and uses the same lookup as the shell.
- [ ] AC6 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_images`, `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling` and report the results.
- [ ] AC7 Update R58 in the ledger with the tests, any finding the recording disproved and the gaps still open. Keep other tickets’ gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use `terminal_questions` with the image stand-in and `terminal_images` for the main composer. Exercise lookup with real profile blocks and controlled key read times.

Use the stock `tools/conpty-capture` harness for AS2 on conhost at 120x40 (ADRs 0001 and 0083). Save compact observations, build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. For unreachable cases, build from source and name the file, symbol and reason in `coverage`. If a recording disproves a finding, follow the recording, pin it with a test and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: input/question-profiles.
Touches shared: `Shell::bind` at `question_action`, `Dialog::input_action`, question hints, `Composer::bind`, `post_no_image` and the shortcut test.
Out of scope: The resume and tour lists, a main composer Attachments row (D25) and image resizing.

## Hints (may be stale)

See `question.rs`, `composer/hints_paste.rs` and `apps/cli/src/adapters/input/tui/tests/shortcuts.rs` in the terminal adapter. `keybindings::shown` takes the first match. The reader of the profile can refresh it before `Chords::press`.

## Open questions

None.
