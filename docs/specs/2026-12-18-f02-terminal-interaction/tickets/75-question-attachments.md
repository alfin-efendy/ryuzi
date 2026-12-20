---
id: f02-terminal-interaction/75
type: story
title: "Browse and remove images in a question’s text option"
status: ready-for-agent
blocked_by: [09, 52, 68]
covers: [R43, R65]
areas: [screen/question-dialog]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 75: Browse and remove images in a question’s text option

## Outcome

Demo path: Choose Other in AskUserQuestion, paste two images, press Down, move between images and remove one. Return to the answer and submit it.

## Why

The Attachments keys have no effect in the option input that owns them. Spec: f02-terminal-interaction R43, R65.

## Interfaces

Consumes (exists at this ticket's base):
- The clipboard stand-in and image paste path (from 09).
- The question dialog’s option input, review and notes (from 52) and dialog cancellation controls (from 68).
- The existing `Attachments` bindings in the key table.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `question-attachments-120x40.json` through the stock harness. Use Other from `tests/fixtures/authorization/ask-user-question-single-and-other-120x40.json` and the clipboard stand-in from `image-paste-120x40.json`. Try no images, one and two distinguishable images, with empty and non-empty text. Capture the sequences below and a revisit before submission. Verify: inspect focus, rows, hints, cursor, remaining images, answer and next mock request per step.
- [ ] AC2 Route `chat:imagePaste` to the focused input. Down with images enters selection at the last image (`chunk-mj5w9p1s.js` `onEnterImageSelection` and `Nn`). With none, keep the ordinary navigation. Verify: compare AS2 with AC1 and `tests/fixtures/authorization/ask-user-question-other-navigation-120x40.json`.
- [ ] AC3 While selected, Right and Left wrap via `attachments:next` and `attachments:previous`. Backspace and Delete invoke `attachments:remove`. Remove the selected image, clamp the index and leave selection after the last removal. With empty text outside selection, test removing the last image directly (`svt`). Verify: replay both ends, a single image and both removal keys. Test the refused-removal branch at the input seam.
- [ ] AC4 Down and Esc run `attachments:exit`. Check Up separately against the input handler. Restore text focus without leaking the same key to the parent. Verify: compare focus and draft after each key, after switching options and after returning. Test dispatch through `chunk-z0vtgbmd.js`’s Attachments bindings.
- [ ] AC5 Match AC1’s remaining images, order and answer on submission. Verify: compare the mock request’s blocks, media types and short functional text. Compare facts for longer Model guidance (ADRs 0025 and 0079). Keep the main composer’s `expected.rule` chip navigation and no-graphics checks green.
- [ ] AC6 Update R43 and the dialog proof in R65. Keep the unrelated resize and transport gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Extend `terminal_questions` and use `terminal_images` as the main composer control. Use synthetic clipboard data only. Test selection and dispatch in the terminal adapter.

Use the stock harness for AS2 on conhost at 120x40 (ADR 0001). Save build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. Build unreachable cases from source and name the reason and symbols in `coverage`. If the recording contradicts this ticket, follow it and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: screen/question-dialog.
Touches shared: question focus, option editing, cancellation and clipboard handling.
Out of scope: a main composer attachments row, the mascot, plugin graphics, image resizing and new AskUserQuestion inputs.

## Open questions

None.
