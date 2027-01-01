---
id: f06-sessions-and-history/28
type: story
title: "The rewind menu offers the conversation alone when file checkpointing is off"
status: draft
blocked_by: []
covers: [R23]
areas: [sessions/rewind-without-checkpoints]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: The rewind menu offers the conversation alone when file checkpointing is off

## Outcome

With file checkpointing turned off, the rewind menu speaks of the conversation alone and offers no restore of files, as the reference does. Demo path: set `fileCheckpointingEnabled` to `false`, edit a file in a Turn, open `/rewind` and compare the screen with the fixture.

## Why

The panel and the confirmation with file checkpointing turned off are recorded nowhere, and Ryuzi always takes the other path. Spec: f06-sessions-and-history R23.

The reference decides both from one switch, read in the rewind panel (chunk-7efwbsvy.js, static reading that the recording confirms or corrects):

- With the switch on, the panel's subtitle is `Restore the code and/or conversation to the point before…`. The confirmation offers `Restore code and conversation`, `Restore conversation` and `Restore code` only for a prompt whose file changes can be restored. For any other prompt it offers `Restore conversation` alone.
- With the switch off, the panel's subtitle is `Restore the conversation to the point before…`, the entries have no file summary, and the confirmation offers `Restore conversation` alone.
- In both cases the confirmation then offers `Summarize from here`, `Summarize up to here` and `Never mind`.
- The switch is false when any settings source holds `fileCheckpointingEnabled: false`. The checkpoint variables are in print mode only.

## Interfaces

Consumes (exists at this ticket's base):
- The rewind panel and its confirmation, which already offer the code choices only for a prompt with restorable file changes (existing).
- Whether file checkpointing is on, from `fileCheckpointingEnabled`. f08-actions-and-tools/18, a ticket of another spec, builds the reading.

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 with `fileCheckpointingEnabled` `false` in the user settings, after two Turns that each edit a file, when `/rewind` is opened and a prompt is chosen, then the subtitle, the rows of the entries and the choices with their digits are recorded as tests/fixtures/sessions/rewind-checkpointing-off-120x40.json. The harness case sets the setting through `user_settings`. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given the same setting in Ryuzi, when `/rewind` is opened and a prompt is confirmed, then the subtitle, the entries and the choices equal the fixture: `Restore conversation` is the only restore choice. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 The ledger row of R23 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid out, against the mock Provider.

## Edge cases to pin

- A Session whose earlier prompts have backups, reopened with the setting turned off: the menu offers what the recording shows, and no file changes.

## Scope

Owns: sessions/rewind-without-checkpoints.
Touches shared: the rewind menu (12).
Out of scope: whether backups are taken and the reading of the setting (f08-actions-and-tools/18), the digits and typed text (12), and what a restore does (23).

## Hints (may be stale)

The rewind menu lives in `apps/cli/src/adapters/input/tui/rewind.rs`. The reference's switch is `Zz` in chunk-apeq4vjx.js.

## Open questions

- Waits for f08-actions-and-tools/18, a ticket of another spec, which builds the reading of the file checkpointing switch.
