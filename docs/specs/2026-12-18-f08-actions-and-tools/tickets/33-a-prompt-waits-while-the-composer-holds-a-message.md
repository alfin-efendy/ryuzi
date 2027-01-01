---
id: f08-actions-and-tools/33
type: story
title: "A prompt waits while the composer holds an unsent message"
status: ready-for-agent
blocked_by: []
covers: [R38, R42]
areas: [permission/waiting]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: A prompt waits while the composer holds an unsent message

## Outcome

While the composer holds a message that was not sent, a permission prompt or a question waits, and it shows once the message is sent, cleared or stashed. Text that is pasted or typed in one go at a prompt goes to the message and answers nothing. Demo path: type half a sentence while the Model's Write is on its way, wait ten seconds, press Ctrl+S, and see the prompt.

## Why

Ryuzi follows 2.1.337: a question waits until the draft has been left alone for a moment, and then takes the keys (`apps/cli/src/adapters/input/tui/tests/question_while_typing.rs`). Spec: f08-actions-and-tools R38, R42.

- 2.1.339: permission prompts and questions wait while there is an unsent message; send, clear or stash it (Ctrl+S) to answer.
- 2.1.339: text that the user pastes, dictates or types in Japanese, Chinese or Korean at a permission prompt goes to the message and is no longer lost.
- 2.1.341: words like "down" or "escape" no longer act as keys in menus and questions when the user types quickly or dictates.

## Interfaces

Consumes (exists at this ticket's base):
- The waiting row `Waiting for permission…`, the held prompt and the draft's stash on Ctrl+S (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/question-waits-for-draft-120x40.json. A draft is in the composer when a Write, a Bash call, a question, a plan approval and a sub-agent's call ask. Each is recorded at once, after 15 seconds without a key, and after the draft is sent, cleared and stashed, with the rows that tell the user what to do. With no draft, a prompt gets a pasted line, a line of Japanese text, and the words `down`, `escape`, `1` and `y` typed as one read. Each case records the grid, the draft, whether the call ran and the requests. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a draft in the composer, when a call asks, then the prompt is not drawn and takes no key for as long as the draft stands, and the waiting row equals the recording. Verify: a test at the shell seam compares the fixture, with the clock advanced by ticks.
- [ ] AC3 Given the draft is sent, cleared or stashed, then the prompt is drawn as recorded, and a sent message is queued as recorded. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given a prompt or a question with an empty composer, when text is pasted, or arrives as one read of several characters, or holds a character outside ASCII, then it goes where the recording puts it and answers nothing. Verify: a test at the shell seam compares the draft and the requests.
- [ ] AC5 Given a word that is the name of a key, typed or dictated, then it is text. Verify: a unit test of the key reader and a test at the shell seam.
- [ ] AC6 Given Ryuzi's own question about another Provider (ADR 0100) and the review of another Session's message, then they wait by the same rule. Verify: a test at the shell seam for each.
- [ ] AC7 The tests of `apps/cli/src/adapters/input/tui/tests/question_while_typing.rs` that pin the moment after the last key are changed to the new rule, and the pull request names them. Verify: the suite is green.
- [ ] AC8 The ledger row of R42 cites the new tests, and its gap keeps only what f05-turns-and-streaming/22 and R43 own. The row of R38 cites them too. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the requests and the Session journal out, against the mock Provider.

## Edge cases to pin

- A draft of spaces only, and a draft that holds only a pasted picture.
- A prompt that is already drawn when the user begins a message: the recording shows whether it goes back to waiting.
- An interrupt (Escape) while a prompt waits ends the Turn as today.

## Scope

Owns: permission/waiting.
Touches shared: the composer's draft and its stash (F02).
Out of scope: Ctrl+C and Ctrl+D at a prompt (f02-terminal-interaction R59), the keys' names in the keybindings file (f02-terminal-interaction R57), and what No tells the Model (34).

## Open questions

None.
