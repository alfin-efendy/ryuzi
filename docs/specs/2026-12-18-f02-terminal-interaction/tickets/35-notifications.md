---
id: f02-terminal-interaction/35
type: story
title: "Notifications, announcements and break nudges are shown"
status: ready-for-agent
blocked_by: []
covers: [R35, R37, R38]
areas: [terminal/notifications]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: Notifications, announcements and break nudges are shown

## Outcome

A desktop notification or a bell is sent through the channel `preferredNotifChannel` names (iTerm2, iTerm2 with bell, kitty, ghostty, the terminal bell or none). `companyAnnouncements` shows one of its announcements at startup. `breakReminder` and `quietHours` show their nudges after sustained use and inside the quiet-hours window. Demo path: Set `preferredNotifChannel`, `companyAnnouncements`, `breakReminder` and `quietHours` and read what is sent.

## Why

R35 is unmeasured: nothing records the notification channels, and Ryuzi sends no notification. R37 is unmeasured: nothing records `companyAnnouncements`, and Ryuzi shows none. R38 is unmeasured: nothing records the nudges, and Ryuzi shows none. Spec: f02-terminal-interaction R35, R37, R38.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R35, R37, R38 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R35: A desktop notification or a bell is sent through the channel `preferredNotifChannel` names (iTerm2, iTerm2 with bell, kitty, ghostty, the terminal bell or none). Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R37: `companyAnnouncements` shows one of its announcements at startup. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 R38: `breakReminder` and `quietHours` show their nudges after sustained use and inside the quiet-hours window. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC5 The ledger rows of R35, R37, R38 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/notifications.
Touches shared: none.
Out of scope: Push notifications to the mobile app (40).

## Open questions

None.
