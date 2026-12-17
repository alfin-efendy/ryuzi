---
id: f02-terminal-interaction/10
type: story
title: "The draft completes emoji, checks spelling and shows hidden characters"
status: ready-for-agent
blocked_by: []
covers: [R52, R53, R54]
areas: [composer/draft-extras]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The draft completes emoji, checks spelling and shows hidden characters

## Outcome

Typing `:name` offers emoji shortcodes and replaces a complete `:name:`, unless `emojiCompletionEnabled` is false. `spellcheck` turns on spell checking of the draft. The hidden-characters variable shows invisible characters of the draft and the transcript. Demo path: Type `:smile` and see the shortcode offered, turn on `spellcheck`, and set the hidden-characters variable.

## Why

R52 is unmeasured: nothing records the emoji typeahead, and Ryuzi has none. R53 is unmeasured: nothing records spell checking, and Ryuzi has none. R54 is unmeasured: nothing records hidden characters, and Ryuzi does not show them. Spec: f02-terminal-interaction R52, R53, R54.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R52, R53, R54 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R52: Typing `:name` offers emoji shortcodes and replaces a complete `:name:`, unless `emojiCompletionEnabled` is false. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R53: `spellcheck` turns on spell checking of the draft. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 R54: The hidden-characters variable shows invisible characters of the draft and the transcript. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC5 The ledger rows of R52, R53, R54 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: composer/draft-extras.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
