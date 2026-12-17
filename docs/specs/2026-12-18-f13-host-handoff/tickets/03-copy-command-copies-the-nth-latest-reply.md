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

- [ ] AC1 The reference's `/copy`, `/copy N`, `/copy` with no reply, an N that is not a positive integer and an N past the last reply are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a Session with two replies, when the user runs `/copy 3`, then the recorded message for an N past the last reply is shown and the clipboard is unchanged. Verify: a test at AS2 compares the screen with the fixture and reads the synthetic clipboard.
- [ ] AC3 Given a Session with no reply, when the user runs `/copy`, then `No assistant message to copy` is shown and nothing is written to the clipboard or to a file. Verify: a test at AS2.
- [ ] AC4 Given a Session with two replies, when the user runs `/copy 0`, `/copy -1` or `/copy abc`, then the recorded message for an N that is not a positive integer is shown, the clipboard is unchanged and nothing is written to a file. Verify: a test at AS2 compares the screen with the fixture and reads the synthetic clipboard for each of the three.
- [ ] AC5 Given a Session with two plain replies, when the user runs `/copy` and `/copy 2`, then the latest and the second latest reply are copied, with the recorded notice. Verify: a test at AS2 reads the synthetic clipboard.
- [ ] AC6 The ledger row of R1 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal program at AS2 of the root spec on conhost (ADR 0001): the screen and a synthetic clipboard, against the mock Provider.

## Scope

Owns: clipboard/copy-command.
Touches shared: the command catalog row of `/copy` (one entry).
Out of scope: the picker of code blocks and quotes (04) and the copy paths (02).

## Open questions

None.
