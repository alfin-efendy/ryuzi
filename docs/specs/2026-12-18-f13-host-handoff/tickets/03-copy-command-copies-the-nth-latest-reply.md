---
id: f13-host-handoff/03
type: story
title: "The copy command copies the Nth latest reply"
status: ready-for-agent
blocked_by: [02]
covers: [R1]
areas: [clipboard/copy-command]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The copy command copies the Nth latest reply

## Outcome

`/copy` copies the latest assistant reply and `/copy N` the Nth latest, with the reference's messages when there is nothing to copy. Demo path: run `/copy`, `/copy 2` and `/copy 9` in a Session with two replies and compare the screen with the recordings.

## Why

Nothing records the reference's `/copy` and `/copy N` messages, and Ryuzi lists `/copy` in its catalog and does nothing on Enter. Spec: f13-host-handoff R1.

## Interfaces

Consumes (exists at this ticket's base):
- `copy_text(text, file_name) -> CopyNotice` (from 02)

Produces (exact, because 04 builds on it):
- `/copy [N]` copies the Nth latest assistant reply, the latest when N is absent

## Acceptance criteria

- [ ] AC1 The reference's `/copy` is recorded as fixtures through the harness, with `tools/conpty-capture` as the terminal and the mock Provider, in these cases: `/copy` and `/copy 2` with two replies; `/copy 3` with two replies; `/copy 2` with one reply; `/copy` with no reply; `/copy abc` with no reply; `/copy 0`, `/copy -1`, `/copy abc` and `/copy 1.5` with two replies; a Session whose latest assistant message is a tool call with no text; a Session whose latest assistant message is an API error from the mock Provider; and a reply that holds a table. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a Session with two replies, when the user runs `/copy 3`, then the screen shows `Only 2 assistant messages available to copy`. Given one reply and `/copy 2`, then it shows `Only 1 assistant message available to copy`. In both cases the clipboard and the temporary folder are unchanged. Verify: a test at AS2 compares the screen with the fixtures, and reads the clipboard that the test seeded with a marker text and restores afterwards (as in 02).
- [ ] AC3 Given a Session with no reply, when the user runs `/copy`, or `/copy abc`, then `No assistant message to copy` is shown, because the reference tests for a reply before it reads the argument, and nothing is written to the clipboard or to a file. Verify: a test at AS2 compares the screen with the fixtures and reads the clipboard.
- [ ] AC4 Given a Session with two replies, when the user runs `/copy 0`, `/copy -1`, `/copy abc` or `/copy 1.5`, then the screen shows `Usage: /copy [N] where N is 1 (latest), 2, 3, … Got: <argument>` with the argument as typed after trimming, the clipboard is unchanged and nothing is written to a file. Verify: a test at AS2 compares the screen with the fixture and reads the clipboard for each of the four.
- [ ] AC5 Given a Session with two plain replies, when the user runs `/copy` and `/copy 2`, then the latest and the second latest reply are copied through `copy_text` with the file name `response.md`, and the screen shows the notice of 02. Verify: a test at AS2 reads the clipboard and compares the screen with the fixture.
- [ ] AC6 Given a Session whose replies are, from the oldest, a text reply, a message that holds only a tool call, and a text reply, when the user runs `/copy 2`, then the first text reply is copied: a message with no text is not counted. An assistant message that is an API error is not counted either. Verify: a test at AS2 compares the clipboard with the fixture for each case.
- [ ] AC7 Given a reply that holds a Markdown table, when the user runs `/copy`, then the copied text has the table re-written as the reference does: every cell padded to its column's widest cell and at least 3 wide, `|` inside a cell escaped as `\|`, line breaks in a cell turned into spaces, and the alignment row from the table's alignments. Verify: a test at AS2 compares the clipboard with the fixture.
- [ ] AC8 Given a Session with more than 20 replies, when the user runs `/copy 21`, then the screen shows `Only 20 assistant messages available to copy`, because the reference counts only the 20 latest. Verify: a unit test of the reply list, because the limit comes from the reference's source (chunk-sh96k28f.js, `Se=20`) and is not recorded.
- [ ] AC9 The ledger row of R1 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal program at AS2 of the root spec on conhost (ADR 0001): the screen and the Windows clipboard, seeded with a marker text and restored, against the mock Provider.

## Edge cases to pin

- The reference reads N as the argument trimmed and passed to JavaScript `Number`, and takes it when it is an integer of at least 1. So `1e0` and `0x2` are valid and `2abc` is not. A unit test of the parse pins this.
- The text of a reply is its text blocks joined by a blank line.
- The notice of the command is not a reply, so a second `/copy` copies the same reply as the first.

## Scope

Owns: clipboard/copy-command.
Touches shared: the command catalog row of `/copy` (one entry).
Out of scope: the picker of code blocks and quotes (04) and the copy paths (02).

## Open questions

None.
