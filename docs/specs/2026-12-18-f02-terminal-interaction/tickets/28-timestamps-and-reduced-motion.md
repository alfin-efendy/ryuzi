---
id: f02-terminal-interaction/28
type: story
title: "Messages are stamped and animations can be reduced"
status: ready-for-agent
blocked_by: []
covers: [R23, R25]
areas: [screen/timestamps-and-motion]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Messages are stamped and animations can be reduced

## Outcome

`showMessageTimestamps` stamps each message with its arrival time, written in `timeFormat` and `timeZone`. `prefersReducedMotion` reduces or turns off the animations (the spinner shimmer and flashes). Demo path: Set `showMessageTimestamps`, `timeFormat`, `timeZone` and `prefersReducedMotion` in the settings file and compare the screen at 120x40 with the recordings.

## Why

R23 is unmeasured: nothing records message timestamps, and Ryuzi has none. R25 is unmeasured: nothing records reduced motion, and Ryuzi does not read `prefersReducedMotion`. Spec: f02-terminal-interaction R23, R25.

## Interfaces

Consumes (exists at this ticket's base):
- The spinner row and its glyph frames in `apps/cli/src/adapters/input/tui/conversation.rs` (existing)
- The settings reader of `crates/ryuzi-engine/src/adapters/output/settings.rs`, which knows these keys by name only (existing)
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's message timestamps are recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder, for `showMessageTimestamps` false and true, and with it true for `timeFormat` `auto`, `12-hour`, `24-hour`, `24-hour-utc`, the pattern `%H:%M`, the pattern `%Y-%m-%d %H:%M`, and the value `nonsense` (read as `auto`), and for `timeZone` `UTC`, `Asia/Jakarta` and `Nowhere/Land` (unknown). The fixture keeps each stamp as its pattern, because the reference's clock cannot be fixed. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R23: Given each case of the AC1 fixture and a controlled clock, then Ryuzi stamps each message at the place and in the form the fixture records, in the zone named, and with `showMessageTimestamps` false or unset draws none. Verify: a test at the AS2 seam compares the AC1 fixture at 120x40 with the controlled clock's stamp in place of the recorded pattern.
- [ ] AC3 The reference's reduced motion is recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures: a Turn with a held reply, with `prefersReducedMotion` false and true, snapshotted at fixed intervals. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id.
- [ ] AC4 R25: Given `prefersReducedMotion` true, then the spinner row and the rows that animate or flash are drawn as the AC3 fixture records, and given false or unset they are drawn as before. Verify: a test at the AS2 seam compares the AC3 fixture at 120x40 and the existing spinner tests pass unchanged.
- [ ] AC5 The ledger rows of R23 and R25 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the rows, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- `timeFormat` is `auto` (the default, follows the locale), `12-hour`, `24-hour`, `24-hour-utc` (written `18:05Z`), or any value that contains `%`, which is a strftime pattern. Any other value reads as `auto`. A pattern replaces the time everywhere, so a message stamp shows only the pattern, and the date appears only when the pattern holds it (chunk-w5hzhzjk.js, the description of `timeFormat`).
- `timeZone` is an IANA name. An unknown name falls back to the system time zone (chunk-w5hzhzjk.js).
- `showMessageTimestamps` defaults to false and `prefersReducedMotion` to unset. `showMessageTimestamps` is read from the settings files first, then from the profile's global state file when its value there differs from the default, then the default (chunk-7vx50zq4.js `kd`, chunk-48dbct1s.js). `timeFormat`, `timeZone` and `prefersReducedMotion` are settings keys only. Ryuzi's files are `~/.ryuzi/settings.json`, `.ryuzi/settings.json` and `~/.ryuzi.json` (ADR 0004, ADR 0005).
- The reference also reduces motion when the screen-reader mode is on (chunk-7efwbsvy.js, `EK(ko.prefersReducedMotion)||Qe()`). That mode is ticket 36's.

## Scope

Owns: screen/timestamps-and-motion.
Touches shared: the spinner row's glyph (with 29).
Out of scope: the rows of other tickets of this set, the clock in the completion row, which is f05-turns-and-streaming's and reads the same two settings, and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. The harness launches the reference at 120x40; `tools/conpty-capture/README.md` lists the step actions. `tests/fixtures/terminal/turn-spinner-row-120x40.json` states, by static reading, that the glyph is a fixed `●` under reduced motion.
- Ryuzi needs the time zone database for IANA names. Which crate supplies it is the builder's choice.

## Open questions

None.
