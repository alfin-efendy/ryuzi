---
id: f06-sessions-and-history/12
type: story
title: "Rewind confirmations match their recordings"
status: draft
blocked_by: []
covers: [R22, R23]
areas: [sessions/rewind-choices]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Rewind confirmations match their recordings

## Outcome

The rewind confirmation takes its digit choices, and it offers only the conversation choices, as the reference does, when file checkpointing is off. Demo path: run `/rewind` with file checkpointing on and off, press the digits, and compare the screens with the fixtures.

## Why

The digit choices of the summarize confirmation are compared by no test. The panel and the confirmation with file checkpointing turned off are recorded nowhere. Spec: f06-sessions-and-history R22, R23.

The reference decides both from one switch, read in the rewind panel (chunk-7efwbsvy.js offset 433286, static reading that the recording confirms or corrects):

- With the switch on, the panel's subtitle is `Restore the code and/or conversation to the point before…`. The confirmation offers `Restore code and conversation`, `Restore conversation` and `Restore code` only for a prompt whose file changes can be restored. For any other prompt it offers `Restore conversation` alone.
- With the switch off, the panel's subtitle is `Restore the conversation to the point before…`, the entries have no file summary, and the confirmation offers `Restore conversation` alone.
- In both cases the confirmation then offers `Summarize from here`, `Summarize up to here` and `Never mind`.
- The switch is false when any settings source holds `fileCheckpointingEnabled: false`. The checkpoint variables are in print mode only. The switch itself is f08-actions-and-tools/18's (spec R23).

## Interfaces

Consumes (exists at this ticket's base):
- The rewind panel and its confirmation, which already offer the code choices only for a prompt with restorable file changes, and the four summarize choices with their digits (existing). A test already compares `tests/fixtures/sessions/rewind-confirmation-120x40.json` for a prompt without file changes.
- Whether file checkpointing is on, from `fileCheckpointingEnabled` and the checkpoint variables (f08-actions-and-tools/18, a ticket of another spec). At this ticket's base Ryuzi reads neither, so the panel always takes the switch-on path. See Open questions.

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/rewind` panel and confirmation with `fileCheckpointingEnabled` set to `false` in the user settings, after two Turns that each edit a file, are recorded as tests/fixtures/sessions/rewind-checkpointing-off-120x40.json, beside `tests/fixtures/sessions/rewind-summarize-digits-120x40.json`. The panel's subtitle, the entries' rows and the confirmation's choices and digits are in it. The harness case sets the setting through `user_settings`. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given the summarize confirmation, when each digit that the recording presses is pressed, then the cell grid after the key, the Session history and the profile files equal `tests/fixtures/sessions/rewind-summarize-digits-120x40.json`. Exactly one summarize request is sent for each digit, and a test compares its facts (the messages it summarizes and the side of the chosen prompt), not the wording of its prose (ADR 0025, ADR 0079). Verify: a test at the shell seam replays the recorded keys against the mock Provider and compares the fixture.
- [ ] AC3 Given file checkpointing turned off, when `/rewind` is opened and a prompt is confirmed, then the panel's subtitle and entries and the confirmation's choices equal tests/fixtures/sessions/rewind-checkpointing-off-120x40.json: `Restore conversation` is the only restore choice. Verify: a test at the shell seam compares the new fixture with the switch turned off in the user settings.
- [ ] AC4 The ledger row of R23 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R22 loses the gap of the digit choices, and what ticket 23 closes stays there until 23 is done. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/rewind-choices.
Touches shared: the reading of the file checkpointing switch, which f08-actions-and-tools/18 builds.
Out of scope: whether snapshots are taken (f08-actions-and-tools/18), the mode, the agents and the files after a restore (23), the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Hints (may be stale)

The rewind confirmation lives in `apps/cli/src/adapters/input/tui/rewind.rs` and its tests in `apps/cli/src/adapters/input/tui/tests/panel.rs`. The reference's switch is `Zz` in chunk-apeq4vjx.js offset 1687616.

## Open questions

- AC3 needs Ryuzi to read the file checkpointing switch, and f08-actions-and-tools/18 builds that reading. Is 12 built after f08-actions-and-tools/18? Recommended answer: yes. AC1, AC2 and the rest of AC4 need nothing from it.
