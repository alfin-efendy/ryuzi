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
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- The @ list's keys and insertion forms as recorded.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/mention-folder-insert-git-120x40.json` and its 80x24 sibling, when replayed, then the inserted folder forms equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/discovery/mention-keys-120x40.json` and its 80x24 twin, when replayed with the recorded agent rows, then the keys equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC3 Given `tests/fixtures/discovery/mention-word-rule-120x40.json` and `tests/fixtures/discovery/mention-word-rule-git-120x40.json`, when replayed, then the search token after a typed or pasted second part equals the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC4 Given the folder, line range and spaced path tests of R24, when run in test roots with different letters, then they pass in both. Verify: a test at the terminal seam, run with two differently named test roots.
- [ ] AC5 The ledger rows of R22, R23 and R24 name the new tests as proof, and the gap of R24 says only that a tool server resource waits for 14. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/mention-keys.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the list's rows (09), tool server resources (14).

## Hints (may be stale)

The key handling is `apps/cli/src/adapters/input/tui/mentions.rs` and `composer.rs`.

## Open questions

None.
