---
id: f02-terminal-interaction/73
type: story
title: "Show reply and completion times in the configured IANA zone"
status: ready-for-agent
blocked_by: [24]
covers: [R23]
areas: [settings/transcript-clock]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 73: Show reply and completion times in the configured IANA zone

## Outcome

Demo path: Set `timeZone` to `Europe/Dublin` on a host in another zone. Finish a Turn and open the detailed transcript. Both clocks show the time in Dublin.

## Why

A valid zone outside UTC and Asia/Jakarta currently falls through to the system clock. Spec: f02-terminal-interaction R23.

## Interfaces

Consumes (exists at this ticket's base):
- Detailed reply stamps and the shared completion clock (from 24).
- ADR 0086. The orchestrator fetches the selected `jiff` release and database dependencies before work starts. The worker builds offline.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Read the staged crate’s manifest and documentation before editing. Confirm how to bundle the database and use it offline. Check the licences and notice obligations for the crate and data, compatibility and documented size information. Verify: cite versions, files, selected features, size evidence and terms in the review. Stop with `needs-decision` if the bundled database cannot be carried.
- [ ] AC2 Resolve IANA names from the bundled rules at the supplied instant, including Asia/Jakarta. Verify: test `Preferences::at` offline with winter and summer instants in Europe/Dublin (`chunk-w5hzhzjk.js` `timeZone`). Derive expected local dates and offsets independently from the staged transition data. Include a date rollover and instants on both sides of a transition. Show a failure on the old code.
- [ ] AC3 Use the same conversion for the reply stamp and completion clock before formatting. Keep the system fallback for missing and unknown names and the UTC override. Verify: compare both clock paths at fixed instants and replay `message-timestamps-120x40.json` (`variants` including `zone-utc`, `zone-asia-jakarta`, `zone-unknown` and `format-24-hour-utc`).
- [ ] AC4 Carry the required notices, pin the resolved dependencies and report the size change. Verify: inspect the locked feature tree, build offline and compare executable bytes before and after in the same profile.
- [ ] AC5 Update R23 with clock proof and retain the unrecorded formats, screen sizes and Session cases. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use `detailed_clock_uses_the_zone_before_formatting` and `clock_settings_ignore_global_state` beside the settings adapter. Run `terminal_shell/detailed.rs` `reply_times` at AS2 on conhost. The fixture’s `coverage` explains why the Jakarta launch alone cannot prove conversion.

## Scope

Owns: settings/transcript-clock.
Touches shared: the engine manifest, workspace lockfile, third-party notices and transcript preferences.
Out of scope: new formats, changing settings precedence, a hosted toggle and a new settings panel.

## Open questions

None.
