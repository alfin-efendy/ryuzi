---
id: f06-sessions-and-history/12
type: story
title: "The rewind menu takes its digits, and typed text closes it"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [sessions/rewind-choices]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: The rewind menu takes its digits, and typed text closes it

## Outcome

Each digit of the rewind confirmation runs its choice at once, and text that is typed while the list of prompts is open goes into the prompt. Demo path: open `/rewind`, type `hello` and read it in the composer, then open it again, choose a prompt and press `3`.

## Why

Two points of the rewind menu are open. Spec: f06-sessions-and-history R22.

- The digit choices of the summarize confirmation are recorded and compared by no test (`tests/fixtures/sessions/rewind-summarize-digits-120x40.json`). In the recording a digit runs its choice without Enter and without a context text. Ryuzi takes no digit for the two summarize choices.
- 2.1.349: "Fixed text typed while the rewind menu is open getting lost or moving the menu's selection: it now closes the menu and goes into the prompt". Ryuzi has the fault: in the list of prompts `j` and `k` move the selection, and any other letter is lost (`key` in `apps/cli/src/adapters/input/tui/rewind.rs`).

What the menu offers with file checkpointing turned off is ticket 28's.

## Interfaces

Consumes (exists at this ticket's base):
- The rewind menu: the list of prompts, and the confirmation with its restore and summarize choices and their digits (existing). A test already compares `tests/fixtures/sessions/rewind-confirmation-120x40.json` for a prompt without file changes.

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run after three Turns, then the screen after each key and the draft are recorded as tests/fixtures/sessions/rewind-typed-text-120x40.json. The cases are (a) `hello` typed in the list of prompts; (b) `j`, `k`, `2` and a space there, each as the first key; (c) a paste there; (d) a letter and a paste in the confirmation while a restore choice has the focus, and while a summarize choice has it; (e) `hello` with a draft that stood in the composer before `/rewind`, opened by Esc Esc. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the cases (a) to (c), when Ryuzi runs them, then the menu closes and the draft holds the typed or pasted text where the recording shows it, no letter is lost, and nothing is restored. A key that still moves the selection in the recording moves it in Ryuzi. Verify: a test at the shell seam compares the rows and the draft.
- [ ] AC3 Given the cases (d) and (e), then the focused choice, the context text and the draft equal the recording. Verify: the same test.
- [ ] AC4 Given the summarize confirmation, when each digit that the recording presses is pressed, then the cell grid after the key, the Session history and the profile files equal `tests/fixtures/sessions/rewind-summarize-digits-120x40.json`. Exactly one summarize request is sent for each digit, and a test compares its facts (the messages it summarizes and the side of the chosen prompt), not the wording of its prose (ADR 0025, ADR 0079). Verify: a test at the shell seam replays the recorded keys against the mock Provider and compares the fixture.
- [ ] AC5 The gap of R22 in `ledger.md` loses the digits and the typed text. What 23 closes stays there until 23 is done. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Edge cases to pin

- The focus on a summarize choice takes the context text, so a digit is a letter of it there, as in the recording of the confirmation.
- A letter that is typed while a restore runs changes nothing and is not lost where the recording keeps it.

## Scope

Owns: sessions/rewind-choices.
Touches shared: none.
Out of scope: file checkpointing turned off (28), the mode, the agents and the files after a restore (23), the keys that other lists bind (F02), the records on stdout (F01) and the other rows of this family.

## Hints (may be stale)

The rewind menu lives in `apps/cli/src/adapters/input/tui/rewind.rs` and its tests in `apps/cli/src/adapters/input/tui/tests/panel.rs`. The actions `messageSelector:*` are F02's, and their default keys may have changed with 2.1.349: the recording says it.

## Open questions

None.
