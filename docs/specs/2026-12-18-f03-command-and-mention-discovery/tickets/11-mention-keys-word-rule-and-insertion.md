---
id: f03-command-and-mention-discovery/11
type: story
title: "The @ list's keys, word rule and inserted forms match their recordings"
status: ready-for-agent
blocked_by: [09]
covers: [R22, R23, R24]
areas: [discovery/mention-keys]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: The @ list's keys, word rule and inserted forms match their recordings

## Outcome

Tab, Enter, Esc and Backspace in the @ list, the word rule while a list is open, and the inserted forms of folders, spaced paths and agents equal the recordings. Demo path: type `@alp`, press Tab and compare with `tests/fixtures/discovery/mention-keys-120x40.json`.

## Why

Rows R22, R23 and R24 are partial: the folder insert, key and word rule recordings are not compared, and a test depends on the letters of its test root. Two entries of the changelog name faults of the list. 2.1.347: "Fixed path lists such as `@./`: Tab closed the list on Windows, and Enter or Tab could overwrite another word or pick a file with a similar name". 2.1.346: "Fixed the `@` list attaching the wrong file, or none, for some names with non-English letters, symbols or spaces". Spec: f03-command-and-mention-discovery R22, R23, R24.

## Interfaces

Consumes (exists at this ticket's base):
- `the @ list holds every agent type the Session offers` (from 09)
- The code and tests of the executable as they stand (existing). Among them the shell-level replay of `tests/fixtures/discovery/mention-keys-80x24.json` and the guard that names `RYUZI_TEST_ROOT` when a root supplies the letters of a query.
Produces (exact, because 14 builds on it):
- The @ list's keys and insertion forms as recorded, each insertion followed by one space.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/mention-folder-insert-git-120x40.json` and `tests/fixtures/discovery/mention-folder-insert-git-80x24.json`, when replayed, then the inserted folder forms equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/discovery/mention-keys-120x40.json`, when replayed step by step as the existing test replays `tests/fixtures/discovery/mention-keys-80x24.json`, with the rows of `claude` and `claude-code-guide` left out (f12/R10) and the other built-in agents (`{agentRow '<name>'}` in the fixture) compared by name, then every row, selection and drawn cursor after each key equals the recording. Verify: a test at the terminal seam compares the fixture at 120x40, beside the existing 80x24 test.
- [ ] AC3 Given `tests/fixtures/discovery/mention-word-rule-120x40.json` and `tests/fixtures/discovery/mention-word-rule-git-120x40.json`, when replayed, then the search token after a typed or pasted second part equals the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC4 Given the folder, line range and spaced path steps of `tests/fixtures/discovery/mention-breadth-120x40.json`, when the test runs under a root whose letters add no absolute path to the list for the queries `src`, `notes` and `my`, then the list rows equal the recording. Given a root whose letters do add one, the test stops before it compares a row and names the root's letters as the cause, as the guard of the agent rows does. Verify: a test at the terminal seam, run under two differently named roots set through `RYUZI_TEST_ROOT`, one of each kind.
- [ ] AC5 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `@./`, `@./src/`, `@../`, `@~/` and a full path are typed, completed with Tab and with Enter with the cursor at the end of the word, inside it and before another word, in a folder that holds `src`, `src-old`, `naïve notes.txt`, `данные (1).txt`, `要約.md`, `a+b.txt` and `it's.txt`, then the rows, the draft and the file that the request attaches are recorded. Verify: the new fixture tests/fixtures/discovery/mention-paths-and-names-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC6 Given the steps of AC5, then Tab keeps the list open on a folder, the chosen path replaces its own word only, and the request attaches the chosen file for each of the names. Verify: a test at the terminal seam compares the fixture and reads the request.
- [ ] AC7 The ledger rows of R22, R23 and R24 name the new tests as proof. R22 and R23 have the state `delivered`, and the gap of R24 says only that a tool server resource waits for 14. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

What a replay cannot compare, by decision: the descriptions of the built-in agents, which are Ryuzi's own; the footer row, because Ryuzi has no auto mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`). Ticket 09 states the same limit for the list's rows.

## Scope

Owns: discovery/mention-keys.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the list's rows (09), tool server resources (14), teammates and Sessions in the list (16).

## Hints (may be stale)

The key handling is `apps/cli/src/adapters/input/tui/mentions.rs` and `apps/cli/src/adapters/input/tui/composer/completion.rs`. The 80x24 replay is `mention_keys_80x24` in `apps/cli/src/adapters/input/tui/tests/mention_recordings.rs`. The root guard is `assert_form` in `apps/cli/tests/terminal_discovery.rs`. The test that depends on the root is `the_mention_list_for_a_folder_a_line_range_and_a_spaced_path`.

## Open questions

None.
