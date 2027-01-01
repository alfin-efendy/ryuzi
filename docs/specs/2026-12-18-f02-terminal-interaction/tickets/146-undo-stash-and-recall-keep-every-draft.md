---
id: f02-terminal-interaction/146
type: story
title: "Undo, the stash and Up keep every draft"
status: ready-for-agent
blocked_by: []
covers: [R44, R46, R47, R55]
areas: [composer/undo-stash-recall]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 146: Undo, the stash and Up keep every draft

## Outcome

Ctrl+_ takes back a paste without the words typed before it, a stashed command waits for Ctrl+S, and a half-written prompt is never lost behind Up. Demo path: type `check this: `, paste two lines and press Ctrl+_. The typed words are still there.

## Why

Four entries of the changelog change delivered behaviour or name a fault that Ryuzi has. Spec: f02-terminal-interaction R44, R46, R47, R55.

- 2.1.348, undo: it removed "typed text along with a paste, completion or history pick", did "nothing after a dialog", and "can now also restore a draft replaced by a recalled prompt that you sent". Ryuzi joins edits that follow each other closely into one step, a paste among them, keeps no step for a recall, and forgets all steps on a submit (`composer/keys_history.rs`, `composer/history_search.rs`).
- 2.1.348, stash: "Fixed a stashed `!` or `/` command returning to the prompt by itself and running with the next line typed; it now waits for `Ctrl+S`". Ryuzi brings every stash back after the next submit.
- 2.1.348, recall: "Fixed a half-written prompt being lost when you pressed `↑` and then opened a dialog or `Ctrl+O`".
- 2.1.354, queue: "Fixed pressing Up after you queued a slash command such as `/clear` and then a message: it joined the two". Ryuzi joins a queued custom command and a queued prompt into one draft (`recall_waiting` in `apps/cli/src/adapters/input/tui/shell.rs`).

## Interfaces

Consumes (exists at this ticket's base):
- The undo steps, the stash, the history and the queue of the composer (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when words are typed and followed at once by a paste, by a Tab completion and by a history pick, each with Ctrl+_ pressed until nothing changes, when the same follows a dialog that was opened and closed, when a recalled prompt is sent over a half-written draft and Ctrl+_ is pressed, when `!ls`, `/model` and a prompt are stashed and another line is sent, when Up, then `/help` or Ctrl+O, then Esc and Down follow a half-written draft, and when `/clear`, a custom command and two prompts are queued and Up is pressed, then the draft, the cursor, the notices and the requests after each key are recorded. Verify: the new fixture tests/fixtures/terminal/composer-undo-stash-recall-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the undo cases, then each step takes back what the recording shows, a paste, a completion and a pick are steps of their own, and undo works after a dialog. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a stashed draft that starts with `!` or `/`, then it stays stashed after a submit and comes back with Ctrl+S on an empty draft. Any other stash comes back after the submit. Verify: the same test.
- [ ] AC4 Given Up over a half-written draft and then a dialog or the detailed transcript, then Down brings the draft back. Verify: the same test.
- [ ] AC5 Given the queue, then Up takes back the entries that the recording shows, a command and a prompt never become one line, and each queued entry is sent or run once. Verify: the same test reads the mock's log.
- [ ] AC6 The recordings `tests/fixtures/terminal/composer-undo-steps-120x40.json` and `tests/fixtures/terminal/composer-stash-replacement-120x40.json` still hold where the new fixture does not differ. Verify: their tests pass, and the pull request lists each step that changed.
- [ ] AC7 The ledger rows of R44, R46, R47 and R55 have the state `delivered` again with the fixture and tests. R55 stays `partial` as long as 186 is open, and its gap then names 186 alone. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: composer/undo-stash-recall.
Touches shared: none.
Out of scope: the picture of a recalled prompt (145) and the rewind menu (F06).

## Open questions

None.
