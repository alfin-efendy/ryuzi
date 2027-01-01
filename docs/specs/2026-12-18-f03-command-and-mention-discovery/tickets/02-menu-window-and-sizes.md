---
id: f03-command-and-mention-discovery/02
type: story
title: "The command menu matches its recorded window, sizes and near misses"
status: ready-for-agent
blocked_by: []
covers: [R1, R2]
areas: [discovery/menu-window]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The command menu matches its recorded window, sizes and near misses

## Outcome

The command menu's five-row window, description column, wraps and cuts equal the recordings at 70x24, 60x20 and 40x20, with the recorded labels and descriptions. The recordings at 120x40 and 80x24 stay compared as they are. Demo path: open the menu at 70x24, 60x20 and 40x20 and compare each with its recording.

## Why

Row R2 is partial: the steps of the 70x24, 60x20 and 40x20 recordings are replayed with Ryuzi's own command list and descriptions, not with the recorded entries. Row R1 has no gap left here except the bundled prompt commands that Ryuzi does not ship yet. Its rule for the letters of a name is ticket 05's. Spec: f03-command-and-mention-discovery R1, R2.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). Among them the tests that already compare `tests/fixtures/discovery/slash-near-miss-and-history-120x40.json`, `menu-window-and-long-names-120x40.json`, `menu-window-and-long-names-80x24.json` and `descriptions-wide-120x40.json`.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the steps of `tests/fixtures/discovery/menu-and-mention-list-40x20.json`, when they are replayed at 40x20 with the recorded labels and descriptions of the built-in commands, then the menu rows equal the recorded rows: description column 20, a label too long for the column cut from its start to 14 cells, a description that does not fit wrapped at a word boundary onto a second row at the same column, and one that needs more than two rows cut to end at cell 37 with `…`. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given the steps of `tests/fixtures/discovery/menu-and-mention-list-70x24.json`, when they are replayed at 70x24 with the recorded labels and descriptions of the built-in commands, then the rows follow the recorded rules: the same wrap, a cut to end at cell 67 with `…`, and no label cut. The description column is the one the rule of R2 gives for Ryuzi's own list (4, plus the longest name, plus 3, held at two fifths of the width plus 4), which is 23. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the steps of `tests/fixtures/discovery/menu-and-mention-list-60x20.json`, when they are replayed at 60x20 with the recorded labels and descriptions of the built-in commands, then the rows follow the recorded rules: the same wrap, a cut to end at cell 57 with `…`, at the column 23 of AC2. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 The ledger rows of R1 and R2 name the new tests as proof, and their gaps say only what waits for f10-extensions-and-hooks/25 and the tickets after it: the bundled prompt commands that Ryuzi does not ship yet, and the description columns 32 at 70x24 and 28 at 60x20 that their long names set. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

What a replay cannot compare, by decision:
- The bundled prompt commands that Ryuzi does not ship: `/claude-api` for good (ADR 0109), and the others until f10-extensions-and-hooks/25 and the tickets after it have built them. The test takes the set from Ryuzi's own command table, so that a command that ships later joins the comparison by itself. The replay leaves their entries out of the recorded list. `/debug`, `/batch`, `/loop` and `/deep-research`, which Ryuzi ships, stay in it and are compared by name, hint and place. Their descriptions are not compared: the fixtures hold them as `{bundledSkillDescription '/name'}`, because ADR 0025 makes bundled prompt text Ryuzi's own.
- The `/connect` entry, which only Ryuzi lists (F04), is left out of the observed rows before they are compared.
- The placeholders `{productName}`, `{assistantName}`, `{activeModelLabel}` and `{instructionsFile}` are read as Ryuzi's names (ADR 0001, ADR 0003, ADR 0018), and the rows of commands whose wording Ryuzi changes for a hosted service follow ADR 0038.
- The footer row, because Ryuzi has no auto mode (ADR 0025) and draws the footer of its default mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).

Guard, not a criterion: the tests that already compare the four 120x40 and 80x24 recordings named under Consumes keep passing.

## Scope

Owns: discovery/menu-window.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the bundled prompt commands (F10), the filter and its tie order (03).

## Hints (may be stale)

The comparing tests live in `apps/cli/tests/terminal_discovery.rs` (`the_menu_and_mention_list_at_narrow_sizes`) and `apps/cli/src/adapters/input/tui/tests/menu_recordings.rs` (`menu_and_mention_list_60x20`, and `entries`, which already reflows the rows whose wording differs). The menu window is `apps/cli/src/adapters/input/tui/menu.rs`.

## Open questions

None.
