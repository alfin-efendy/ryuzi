---
id: f02-terminal-interaction/10
type: story
title: "The draft completes emoji, checks spelling and shows hidden characters"
status: draft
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

Typing `:name` offers emoji shortcodes and typing `:name:` replaces the shortcode with its emoji, unless the setting `emojiCompletionEnabled` is `false`. The setting `spellcheck` underlines misspelled words of the draft, using an installed spell checker. The variable `RYUZI_SHOW_HIDDEN_CHARACTERS` shows invisible characters in the boxes that the reference draws them in. Demo path: type `:smi` and see the offered shortcodes, type `:smile:` and see the emoji, turn on `spellcheck` with a checker on PATH and see a misspelled word underlined.

## Why

R52 is unmeasured: nothing records the emoji typeahead, and Ryuzi has none. R53 is unmeasured: nothing records spell checking, and Ryuzi has none. R54 is unmeasured: nothing records hidden characters, and Ryuzi does not show them. Spec: f02-terminal-interaction R52, R53, R54.

The reference's rules, from its source:
- Emoji: a popup opens when the text before the cursor ends with `:` and two or more characters of `a-z 0-9 _ + -` after a start or a space (chunk-7efwbsvy.js, `eTe`). It lists at most 20 names that contain the typed text, names that start with it first and shorter names first, each with the description `:name:` (chunk-djgh05t1.js). Typing the closing `:` of a complete `:name:` replaces it with the emoji when the name exists. Accepting a row replaces the typed part.
- Spell checking: an external checker named `aspell`, `hunspell` or `ispell` (setting `spellcheck.checker`, default `auto`, the first found on PATH) is started in pipe mode (`-a`) and fed `^word word ... ` lines. It answers `*`, `+` or `-` for a correct word, `& word n m: ...` or `# word n` for a misspelled one (chunk-w5hzhzjk.js, chunk-7efwbsvy.js `dbt`). The settings are `enabled`, `checker`, `language` and `color`, read from user, flag and managed settings only. With no checker found, nothing happens.
- Hidden characters: the variable's value, or a vendor flag that is off by default, turns the display on (chunk-wt4btwz5.js). Ryuzi has no vendor flag, so only the variable turns it on.

## Interfaces

Consumes (exists at this ticket's base):
- The draft, its suggestion menu for slash commands and the `@` file names, and the settings reader (existing).
Produces (exact, because no other ticket builds on it):
- The setting `emojiCompletionEnabled` (boolean, default true), the setting `spellcheck` with the keys `enabled`, `checker`, `language` and `color`, and the environment variable `RYUZI_SHOW_HIDDEN_CHARACTERS` (ADR 0004 gives the name).

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R52, R53 and R54 is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`, at 120x40. R52 covers `:s`, `:sm`, `:smi`, a down key and the accept key, `:smile:` typed whole, and the same with `emojiCompletionEnabled` set to `false`. R53 covers a draft with one misspelled and one correct word with `spellcheck.enabled` true, then false, a `language` value passed through, a checker that is absent, and the block placed in the project settings. R54 covers a draft and a Tool result that hold a zero-width space, a no-break space and a tab, with the variable set to `1` and unset. The spell checker is a stand-in executable named `aspell.exe` placed first on the launch's PATH, built from `tools/` in this repository, which answers the pipe protocol above from a list of known words and prints the arguments it was started with to a file in the probe's home. No system checker is used. Verify: manual: the fixtures exist, their `comparator` field names build 2.1.337, their `size` is 120x40, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R52: Given the AC1 fixture, then the popup rows, the selected row and the draft after each key are those of the fixture, with at most 20 rows ordered as above, and a typed `:smile:` becomes the emoji and the cursor sits after it. Given `emojiCompletionEnabled` false, then neither the popup nor the replacement happens. Verify: AS2 test against the fixture at 120x40, and a unit test of the name ordering and the 20-row limit with the names of chunk-djgh05t1.js.
- [ ] AC3 R53: Given the stand-in checker on PATH and `spellcheck.enabled` true in the user settings, then the misspelled word is underlined in the draft rows, the correct word is not, and the arguments file shows `-a` and the language option as the reference passes them (`--lang=<language>` for aspell). Given `enabled` false or unset, a block in the project settings, or no checker found, then nothing is underlined. Every row and style is that of the fixture. Verify: AS2 test against the fixture at 120x40, and AS4 for the arguments file.
- [ ] AC4 R54: Given `RYUZI_SHOW_HIDDEN_CHARACTERS` set, then the invisible characters of the draft and of the boxes the fixture shows are drawn as the fixture records, and given it unset, then they are not. Verify: AS2 test against the fixture at 120x40.
- [ ] AC5 The ledger rows of R52, R53 and R54 in `ledger.md` have the state `delivered`, name the new tests as proof and have no gap, and `index.md` is regenerated. Verify: read the rows; `make docs-check` prints no failure; `make docs-index` leaves no change.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40, the size the harness records. The styled spans of the snapshot hold the underline. The stand-in checker is a child process of the launch under the probe's home, like the stand-in editor of the existing recordings.

## Edge cases to pin

- A word of more than 128 characters, or one with a space or a control character, is not sent to the checker (chunk-7efwbsvy.js: `BVo`, `HVo`).
- A checker that does not answer within 15 seconds is dropped (`OVo`); not recorded, so only a unit test.

## Scope

Owns: composer/draft-extras.
Touches shared: the settings reader (two new keys).
Out of scope: The other suggestion menus. The colour theme's error colour (ticket 18), which the underline uses when `color` is not set.

## Hints (may be stale)

The reference's emoji table is chunk-djgh05t1.js, its spell checker class is `dbt` in chunk-7efwbsvy.js and its settings text is in chunk-w5hzhzjk.js.

## Open questions

Larger than M: split before it is built.
