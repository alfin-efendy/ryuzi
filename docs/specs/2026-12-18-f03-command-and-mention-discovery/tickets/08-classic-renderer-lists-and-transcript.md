---
id: f03-command-and-mention-discovery/08
type: story
title: "The classic lists and the transcript under an open list match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R18, R19]
areas: [discovery/classic-lists]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The classic lists and the transcript under an open list match their recordings

## Outcome

The classic renderer's list size, indicator row, window and padding at 70x24, 60x20 and 40x20, and its submissions at 80x24, equal the recordings. Demo path: open the menu in the classic renderer at 70x24 and compare with `tests/fixtures/discovery/classic-list-size-70x24.json`.

## Why

Row R18 is partial: six list-size recordings and the submissions launch of the classic panels recording are not compared. Row R19 is delivered (`transcript_under_open_list_120x40` is in its ledger proof), so this ticket only keeps it true. Spec: f03-command-and-mention-discovery R18, R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). Among them the test that compares `tests/fixtures/discovery/transcript-under-open-list-120x40.json`.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/classic-list-size-70x24.json`, `classic-list-size-60x20.json` and `classic-list-size-40x20.json`, when their steps are replayed in the classic renderer with the recorded entries of the built-in commands, then the list takes the recorded `listSize` rows, shows the indicator row when it holds more entries than that, and its window and the wrapped or cut descriptions follow the recorded `windowModel`, for the unfiltered menu, `/he`, the no-match row and the @ list. Verify: a test at the terminal seam compares the three fixtures.
- [ ] AC2 Given `tests/fixtures/discovery/classic-list-padding-70x24.json`, `classic-list-padding-60x20.json` and `classic-list-padding-40x20.json`, when their steps are replayed in the classic renderer, then the frame is the rule, the composer, the rule and the recorded `listSize` list rows, a no-match row or short list is followed by blank rows up to that size, and the composer sits on the row of `listViews` after eight unknown commands. Verify: a test at the terminal seam compares the three fixtures.
- [ ] AC3 Given the launch `submissions: launch 3` of `tests/fixtures/discovery/classic-renderer-panels-80x24.json`, when replayed, then the cells after `look at @README.md please` and `thanks` equal the recording, the row `⎿  Read README.md (3 lines)` included. Verify: a test at the terminal seam compares the launch.
- [ ] AC4 The ledger row of R18 names the new tests as proof, and its gap says only what waits for f10-extensions-and-hooks/25 and the tickets after it (the bundled prompt entries that Ryuzi does not ship yet and the description columns their long names set). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent before a prompt is submitted (ADR 0007).

What a replay cannot compare, by decision:
- The bundled prompt commands that Ryuzi does not ship: `/claude-api` for good (ADR 0109), and the others until f10-extensions-and-hooks/25 and the tickets after it have built them. The test takes the set from Ryuzi's own command table, so that a command that ships later joins the comparison by itself. `/debug`, `/batch`, `/loop` and `/deep-research`, which Ryuzi ships, stay in it and are compared by name, hint and place. Their descriptions are not compared: the fixtures hold them as `{bundledSkillDescription '/name'}`, because ADR 0025 makes bundled prompt text Ryuzi's own. The replay leaves the other bundled entries out of the recorded list and applies the recorded `windowModel` to the entries Ryuzi lists, with the description column the rule of R2 gives for Ryuzi's own list.
- The `/connect` entry, which only Ryuzi lists (F04), is left out of the observed rows.
- The placeholders `{productName}`, `{activeModelLabel}` and `{workspace}` of the header are read as Ryuzi's own rows (ADR 0001, ADR 0003, ADR 0018).
- The footer row, because Ryuzi has no auto mode (ADR 0025) and draws the footer of its default mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).
- The requests of the submissions launch: the recorded session-naming requests are not compared (ADR 0007 allows a title request only after a submitted prompt, and only with a configured helper model), and what the mention attaches to the request is F07's.

Guard, not a criterion: the tests of R19 named in the ledger keep passing.

## Scope

Owns: discovery/classic-lists.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the help panel keys (07), what a submitted mention sends (F07).

## Hints (may be stale)

The row-count rule is in `apps/cli/src/adapters/input/tui/menu.rs`; the transcript cover is in `apps/cli/src/adapters/input/tui/view.rs`; the classic lists are compared today by `the_menu_and_mention_list_in_the_classic_renderer` in `apps/cli/tests/terminal_discovery.rs`.

## Open questions

None.
