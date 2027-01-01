---
id: f02-terminal-interaction/177
type: story
title: "The stamp of a reply is right in a zone with summer time and after a resume"
status: ready-for-agent
blocked_by: []
covers: [R23]
areas: [transcript/stamp-clock]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 177: The stamp of a reply is right in a zone with summer time and after a resume

## Outcome

The detailed transcript tells when each reply came, in the zone and the form that the settings name, also for a Session of half a year ago. Demo path: set `timeZone` to `Europe/Dublin`, resume a Session with a reply of January and one of July, and press Ctrl+O. The stamp of July is one hour ahead of UTC, and the one of January equals UTC.

## Why

`tests/fixtures/terminal/message-timestamps-120x40.json` was recorded on a computer at UTC+07:00 in December, so it shows no zone with seasonal changes, and only unit tests prove the conversion. Nothing records the stamp of a resumed Session, of a sub-agent's call, or at 80x24. Spec: f02-terminal-interaction R23.

## Interfaces

Consumes (exists at this ticket's base):
- The stamps of the detailed transcript, the completion row's clock and the bundled time zones (existing, ADR 0086).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with a seeded Session whose replies and one Agent call carry times in January and July and one minute before and after 2026-03-29T01:00:00Z, when it is resumed and Ctrl+O is pressed, with `timeZone` `Europe/Dublin`, `America/New_York`, `UTC`, `Nowhere/Land` and unset, with `timeFormat` `auto`, `12-hour`, `24-hour`, `24-hour-utc`, `%H:%M` and `%Y-%m-%d %H:%M`, once with `LC_ALL=de_DE.UTF-8`, and at 80x24, then the stamps with their columns and the completion row of a new Turn are recorded. Verify: the new fixture tests/fixtures/terminal/message-timestamps-zones-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each case, then Ryuzi's stamps of the replies and of the Agent call equal the recording, the Model's name in its place. Verify: a test at the terminal seam compares the fixture. The case without `timeZone` is compared with the system zone of the recording set for the test.
- [ ] AC3 Given a name that is no time zone, then the system's zone is used, as recorded. Given the two times around the change of the clock in `Europe/Dublin`, then their stamps lie one hour and two minutes apart. Verify: the same test.
- [ ] AC4 Given a locale whose clock has 24 hours, then `auto` shows what the recording shows, or the ledger says that the reference reads the locale from a place that the harness cannot set. Verify: the same test.
- [ ] AC5 The ledger row of R23 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A reply whose record has no time.

## Scope

Owns: transcript/stamp-clock.
Touches shared: none.
Out of scope: more stamps behind the hosted flag (D15), and the panel of `/config` (f09-settings-and-policy/24).

## Hints (may be stale)

The clock is `Preferences` in `crates/ryuzi-engine/src/adapters/output/settings/transcript.rs`.

## Open questions

None.
