---
id: f03-command-and-mention-discovery/03
type: story
title: "The filter, aliases and argument rows match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R3, R4, R5]
areas: [discovery/filter-and-completion]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The filter, aliases and argument rows match their recordings

## Outcome

Filtering after `/`, the tie order, the no-match row, aliases and the argument rows of `/config`, `/mcp`, `/plugin` and `/tui` equal the recordings. Demo path: type `/qui`, `/he`, `/mcp ` and `/tui ` in the menu and compare each with its recording.

## Why

Rows R3, R4 and R5 are partial: their tie order, unled filters, argument rows and alias fixtures are not compared. The argument rows of `/model` are not part of it: the recording lists the comparator's Model aliases (`default`, `opus`, `fable`, `sonnet`, `haiku`) with their prices, Ryuzi has no built-in Model alias (ADR 0001, ADR 0003), and its `/model` is the Model and Combo picker (F04). The ledger keeps that gap. The strings of 2.1.358 do not show the alias `/bashes` of `/tasks` by itself, so the aliases are typed once in that build. Spec: f03-command-and-mention-discovery R3, R4, R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/argument-hints-and-tie-order-120x40.json` and `tests/fixtures/discovery/filter-tie-order-classic-120x40.json`, when their filters are replayed, then the order of the matches that rank alike equals the recorded order. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/discovery/no-match-row-and-unled-filters-120x40.json` and its classic twin `no-match-row-and-unled-filters-classic-120x40.json`, when replayed, then the no-match row and every unled filter (Up, Down, Tab and Enter from no selection) equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC3 Given the launch `launch 2: argument rows after Tab` of `tests/fixtures/discovery/argument-rows-and-hidden-commands-120x40.json`, when its steps for `/config`, `/mcp`, `/plugin` and `/tui` are replayed, then the hint, the rows and their descriptions equal the recording, Down and Up move the selection, and Tab writes the selected value (`/tui classic`, `/mcp reconnect `, `/plugins list`, `/config autoCompact=`). The rows after the ones the recording shows are unmeasured. Verify: a test at the terminal seam compares the steps of the four commands.
- [ ] AC4 Given `tests/fixtures/discovery/alias-tab-capitals-and-wide-notices-120x40.json` and its classic twin, when replayed, then the alias rows, Tab on an alias, the names in other capitals, the wide notices and the history line equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC5 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `/bashes`, `/peers` and every other alias of `research/surface.md` that names R5 is typed in the composer, each after the name of its own command, then the entry that the menu shows for both is recorded. An alias that finds nothing where its command's own name has an entry is gone from 2.1.358 (ADR 0103): Ryuzi drops it, and its surface row, R5 and the row of its command follow (`/tasks` is f12-background-and-delegated-work/R32). A command that shows no entry either, as one that needs a sign-in, says nothing about its alias, which stays. Verify: the new fixture tests/fixtures/discovery/aliases-120x40.json exists, names the reference build, and `make docs-check` accepts it, and a unit test compares the aliases of Ryuzi's table with it.
- [ ] AC6 The ledger rows of R3 and R5 name the new tests as proof, and their gaps say only what waits for f10-extensions-and-hooks/25 and the tickets after it (the bundled prompt entries of the recorded lists that Ryuzi does not ship yet). The ledger row of R4 names them too, and its gap says only the `/model` rows and those entries. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

What a replay cannot compare, by decision:
- The bundled prompt commands that Ryuzi does not ship: `/claude-api` for good (ADR 0109), and the others until f10-extensions-and-hooks/25 and the tickets after it have built them. The test takes the set from Ryuzi's own command table, so that a command that ships later joins the comparison by itself. The replay removes their entries from the recorded list, which does not change the order of the others. `/debug`, `/batch`, `/loop` and `/deep-research`, which Ryuzi ships, stay in it and are compared by name, hint and place. Their descriptions are not compared: the fixtures hold them as `{bundledSkillDescription '/name'}`, because ADR 0025 makes bundled prompt text Ryuzi's own.
- The `/connect` entry, which only Ryuzi lists (F04), is removed from the observed rows before they are compared.
- The placeholders `{productName}`, `{assistantName}`, `{activeModelLabel}` and `{instructionsFile}` are read as Ryuzi's names (ADR 0001, ADR 0003, ADR 0018), and the rows and notices of commands whose wording Ryuzi changes for a hosted service follow ADR 0038.
- The footer row, because Ryuzi has no auto mode (ADR 0025) and draws the footer of its default mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).

Guard, not a criterion: the tests that already compare the `/color` and `/effort` argument rows keep passing.

## Edge cases to pin

- `/plu` then Tab writes `/plugins` (the alias the filter showed) and lists the rows of `/plugin`.

## Scope

Owns: discovery/filter-and-completion.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: what each command does when it runs (the family of its subject), the menu window (02), the argument rows of `/model` (F04; no accepted ADR says what rows Ryuzi lists there), the bundled prompt commands (F10), the Sessions that `/resume <text>` lists (17) and a command name inside a prompt (18).

## Hints (may be stale)

The ranking is `crates/ryuzi-engine/src/domain/command.rs` and `crates/ryuzi-engine/src/domain/fuzzy.rs`; the argument rows of `/color` and `/effort` are `choices_for` in `command.rs`. For the complete `/config` key list beyond the recorded rows, the comparator's source holds `getConfigArgumentCompletions` and `listConfigKeys` in `chunk-dpexs57a.js`; name the file and the lines used in the pull request.

## Open questions

None.
