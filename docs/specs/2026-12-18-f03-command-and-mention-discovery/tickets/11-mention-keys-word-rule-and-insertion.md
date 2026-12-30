---
id: f03-command-and-mention-discovery/11
type: story
title: "The @ list's keys, word rule and inserted forms match their recordings"
status: ready-for-agent
blocked_by: []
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

Rows R22, R23 and R24 are partial: the folder insert, key and word rule recordings are not compared, and a test depends on the letters of its test root. Spec: f03-command-and-mention-discovery R22, R23, R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). Among them the shell-level replay of `tests/fixtures/discovery/mention-keys-80x24.json` and the guard that names `RYUZI_TEST_ROOT` when a root supplies the letters of a query.
Produces (exact, because 14 builds on it):
- The @ list's keys and insertion forms as recorded, each insertion followed by one space.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/mention-folder-insert-git-120x40.json` and `tests/fixtures/discovery/mention-folder-insert-git-80x24.json`, when replayed, then the inserted folder forms equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/discovery/mention-keys-120x40.json`, when replayed step by step as the existing test replays `tests/fixtures/discovery/mention-keys-80x24.json`, with the rows of the built-in agents (`{agentRow '<name>'}` in the fixture) left out, then every other row, selection and drawn cursor after each key equals the recording. Verify: a test at the terminal seam compares the fixture at 120x40, beside the existing 80x24 test.
- [ ] AC3 Given `tests/fixtures/discovery/mention-word-rule-120x40.json` and `tests/fixtures/discovery/mention-word-rule-git-120x40.json`, when replayed, then the search token after a typed or pasted second part equals the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC4 Given the folder, line range and spaced path steps of `tests/fixtures/discovery/mention-breadth-120x40.json`, when the test runs under a root whose letters add no absolute path to the list for the queries `src`, `notes` and `my`, then the list rows equal the recording. Given a root whose letters do add one, the test stops before it compares a row and names the root's letters as the cause, as the guard of the agent rows does. Verify: a test at the terminal seam, run under two differently named roots set through `RYUZI_TEST_ROOT`, one of each kind.
- [ ] AC5 The ledger rows of R22, R23 and R24 name the new tests as proof. The gap of R22 says only that the rows of the built-in agents wait for F12, and the gap of R24 says only that a tool server resource waits for 14. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

What a replay cannot compare, by decision: the rows of the built-in agents (F12), because Ryuzi ships none and the fixtures hold their descriptions as placeholders; the footer row, because Ryuzi has no auto mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`). Ticket 09 states the same limit for the list's rows.

## Scope

Owns: discovery/mention-keys.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the list's rows (09), tool server resources (14).

## Hints (may be stale)

The key handling is `apps/cli/src/adapters/input/tui/mentions.rs` and `apps/cli/src/adapters/input/tui/composer/completion.rs`. The 80x24 replay is `mention_keys_80x24` in `apps/cli/src/adapters/input/tui/tests/mention_recordings.rs`. The root guard is `assert_form` in `apps/cli/tests/terminal_discovery.rs`. The test that depends on the root is `the_mention_list_for_a_folder_a_line_range_and_a_spaced_path`.

## Open questions

None.
