---
id: f02-terminal-interaction/29
type: story
title: "The spinner row and the completion row match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [screen/spinner]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: The spinner row and the completion row match their recordings

## Outcome

The spinner row shows a verb, its frames, the elapsed time and tips, with the verbs and tips that `spinnerVerbs`, `spinnerTipsEnabled` and `spinnerTipsOverride` set. Demo path: Hold a Turn for 35 seconds at 120x40 and compare the spinner row and the tip row with the recordings. The completion row after the Turn is f05-turns-and-streaming's and is not part of this ticket, although the title still names it.

## Why

R24 is partial: `tests/fixtures/terminal/turn-spinner-row-120x40.json` is compared by no test, Ryuzi draws no tip row at all, and it draws the verb `Working` without reading `spinnerVerbs`. The completion row and `showTurnDuration` are f05-turns-and-streaming R2 (product-parity R6). The records the screen also draws are F01's. Spec: f02-terminal-interaction R24.

## Interfaces

Consumes (exists at this ticket's base):
- The spinner row, its frames and its timer in `apps/cli/src/adapters/input/tui/conversation.rs` (`spinner`), with the tests `the_spinner_plays_its_frames_forward_then_back` and `the_spinner_shows_the_elapsed_seconds_after_16_seconds_without_reply_text` (existing)
- The settings reader of `crates/ryuzi-engine/src/adapters/output/settings.rs`, which knows these keys by name only (existing)
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's spinner settings are recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder, with a reply held for 40 seconds: `spinnerVerbs` as `{"mode":"replace","verbs":["Zonking"]}`, as `{"mode":"append","verbs":["Zonking"]}` and as `{"mode":"replace","verbs":[]}`; `spinnerTipsEnabled` false; `spinnerTipsOverride` with `tips` of a string and of an object holding `id`, `text`, `cooldownSessions` and `priority`, with `excludeDefault` true, with `label` `Hint`, and with `tipsFile` naming a JSON file under the run's home; and the reference's `CLAUDE_CODE_FORCE_TIP_ID` set to the `id` of a custom tip. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R24: Given each `spinnerVerbs` case of the AC1 fixture, then the spinner row shows the verb the fixture records with the same frames and spacing, and with no setting it shows `Working`. Verify: a test at the AS2 seam compares the AC1 fixture at 120x40.
- [ ] AC3 R24: Given a Turn older than 30 seconds, then the tip row appears below the spinner row as `tests/fixtures/terminal/turn-spinner-row-120x40.json` records it, with the product name in place of the reference's, and given each `spinnerTipsEnabled` and `spinnerTipsOverride` case of the AC1 fixture the tip row shows the tip and the label the fixture records, or none. Verify: a test at the AS2 seam compares that fixture and the AC1 fixture at 120x40.
- [ ] AC4 R24: Given the recording `tests/fixtures/terminal/turn-spinner-row-120x40.json`, then Ryuzi draws the same spinner row for every state of its three variants: the frames in their order, the elapsed time after 16 seconds or the first reply text, the token count, and the minute form. The completion row is compared by f05, not here. Verify: a test at the AS2 seam compares that fixture's spinner rows at 120x40 with the verb, the elapsed numbers and the clock normalized as the fixture's `normalizations` say.
- [ ] AC5 The ledger row of R24 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- A `replace` list that is not empty is the whole list. Otherwise the list is the default verbs followed by the `verbs` of the setting, whatever the mode, and when that list is empty the verb is `Working` (chunk-q7st27q0.js, `TOr`). The verb is picked at random from the list, so a test with several verbs checks membership.
- The tip row holds a label and a tip. The label is `Tip` unless `spinnerTipsOverride.label` sets it. `tipsFile` is an absolute path or a path under `~/`, is read once per process and is honoured from the user's settings, `--settings` and the on-disk managed settings only (chunk-w5hzhzjk.js). A tip is a string or an object with `id`, `text`, `cooldownSessions` and `priority`. `excludeDefault` true leaves only the custom tips.
- The default tip of a fresh profile is the `/btw` tip. It shows when `spinnerTipsEnabled` is not false, the profile's `btwUseCount` is 0 and the Turn is older than 30000 ms, and it is hidden while a retry status is shown (`turn-spinner-row-120x40.json`, `static`). Other default tips were never recorded, so no other default tip is drawn.
- The reference's variable is `CLAUDE_CODE_FORCE_TIP_ID`. The recording sets that name and Ryuzi's test sets `RYUZI_FORCE_TIP_ID` (ADR 0004). The reference keeps a `tipsHistory` object in its global state file (chunk-48dbct1s.js), which is `~/.ryuzi.json` for Ryuzi (ADR 0004). The AC1 fixture shows what a shown tip writes into it, through the copy of the profile that the harness leaves after the run.
- The settings are read from `~/.ryuzi/settings.json` and `.ryuzi/settings.json` (ADR 0004, ADR 0005).

## Scope

Owns: screen/spinner.
Touches shared: the spinner row's glyph (with 28).
Out of scope: the rows of other tickets of this set, the completion row and `showTurnDuration` (f05-turns-and-streaming R2), the glyph under reduced motion (28), and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. `b2.held(ms, script)` of the harness holds a reply for `ms` milliseconds. The harness launches the reference at 120x40; `tools/conpty-capture/README.md` lists the step actions.
- Ryuzi words the `/btw` entry of its command menu as "Ask a side question without interrupting Ryuzi" (`apps/cli/src/adapters/input/tui/tests/menu_recordings.rs`).

## Open questions

None.
