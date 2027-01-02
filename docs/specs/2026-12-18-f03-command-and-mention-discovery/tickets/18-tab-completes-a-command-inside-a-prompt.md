---
id: f03-command-and-mention-discovery/18
type: story
title: "Tab completes a command name inside a prompt"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [discovery/command-in-a-prompt]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Tab completes a command name inside a prompt

## Outcome

With the cursor at the end of `/sim` in the middle of a prompt, Tab completes the command that matches, built-in commands included. With several matches the user picks one from a list. That list opens while typing in the fullscreen renderer, and on Tab in the classic one. Demo path: with a skill `simplify`, type `tidy the code and then /sim` and press Tab. The draft ends in `/simplify `.

## Why

Ryuzi opens the menu only at the start of the draft and does nothing on Tab elsewhere. In the reference a slash after white space or after `。`, `、`, `？` or `！` starts such a name when the draft does not begin with one of a few commands. In the fullscreen renderer, typing opens the list, also for one match, and Tab takes the chosen or the first row (`18-list`, `18-open`). In the classic renderer, typing shows the rest of the first name after the caret. Tab takes the only match, and with several it opens a list that follows the typing (`18c-list`, `18c-follow`). The list holds built-in commands too (`18-kinds`). Static reading: chunk-7efwbsvy.js, `mid-command`, `iN`, `GG`, `BRe`. Spec: f03-command-and-mention-discovery R31.

## Interfaces

Consumes (exists at this ticket's base):
- The command table and its filter, and the list rows of the menu (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/discovery/command-in-a-prompt-120x40.json holds the typed names, the keys, the draft, the rows and the cursor in the fullscreen and the classic renderer, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given each step, then the draft, the rows and the cursor equal the recording, and the list holds the recorded kinds of command only. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given no list open and no such name at the cursor, then Tab does what it does today. Verify: the existing composer tests pass.
- [ ] AC4 Given the prompt is submitted, then it goes out as typed, and no command runs because of the name. Verify: a test reads the request.
- [ ] AC5 The ledger row of R31 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Edge cases to pin

- A name starts at `/` after white space, a new line, `。`, `、`, `？` or `！`. It does not start after `(`, `.`, `,`, `/` or a letter (`18-trigger`, `18-cursor`).
- No name completes when the draft begins with `/resume`, `/plugin`, `/plugins`, `/marketplace`, `/add-dir` or `/cd`. It completes after `/help`, `/model`, a skill or an unknown command (`18-trigger`).
- The letters match the start of the name or of the part after `:`, in any case. Aliases such as `/qui` do not match, and a skill with `user-invocable: false` does not show (`18-kinds`).
- A name that is already whole, with no longer match, opens nothing. The whole name around the caret is matched, not only the part left of it (`18-trigger`, `18-cursor`).
- After `tidy /`, typing shows nothing and Tab opens all commands of the menu (`18-slash-alone`).
- A completion adds one space, or keeps the space that follows, and puts the caret after it (`18-cursor`).
- With a list open and no row chosen, Enter submits the draft as typed. Enter on a chosen row completes and submits nothing (`18-open`).
- The request holds the draft as typed. For a whole skill name the reference also adds a system message about that name, which is out of scope here (`18-submit`).

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: discovery/command-in-a-prompt.
Touches shared: the composer's Tab key.
Out of scope: what a skill name inside a submitted prompt tells the Model (F10).

## Open questions

None.
