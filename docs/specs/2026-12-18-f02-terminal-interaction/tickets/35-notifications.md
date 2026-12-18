---
id: f02-terminal-interaction/35
type: story
title: "Notifications, announcements and break nudges are shown"
status: ready-for-agent
blocked_by: [37]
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

A desktop notification or a bell is sent through the channel `preferredNotifChannel` names (`auto`, `iterm2`, `iterm2_with_bell`, `kitty`, `ghostty`, `terminal_bell` or `notifications_disabled`). `companyAnnouncements` shows one of its announcements at startup. `breakReminder` and `quietHours` show their nudges after sustained use and inside the quiet-hours window. Demo path: Set `preferredNotifChannel`, `companyAnnouncements`, `breakReminder` and `quietHours` in the user settings and read what is sent and shown.

## Why

R35 is unmeasured: nothing records the notification channels, and Ryuzi sends no notification. R37 is unmeasured: nothing records `companyAnnouncements`, and Ryuzi shows none. R38 is unmeasured: nothing records the nudges, and Ryuzi shows none. `auto`, the default channel, picks the channel from the terminal's identity, which 37 builds. Spec: f02-terminal-interaction R35, R37, R38.

## Interfaces

Consumes (exists at this ticket's base):
- The terminal identity, the name of the terminal that the environment variables give (from 37).
- The permission prompts of the shell (existing). The idle wait after a reply, which raises the idle prompt's notification, does not exist yet, and this ticket builds it.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R35, R37 and R38 is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. For R35 the cases are: each value of `preferredNotifChannel` and one value outside the list, with a permission prompt left waiting and with the idle prompt after `messageIdleNotifThresholdMs` (the global state file's key; default 60000, set low in the case); `auto` in each terminal that 37's recording lists; and a launch with `CLAUDE_CODE_DISABLE_NOTIFICATION_PRESENCE_CHECK` set. For R37 the cases are: one announcement, and two announcements over several launches. For R38 the cases are: `breakReminder` with `enabled`, `intervalMinutes` 1 and `message`; the same with `breakThresholdMinutes` crossed by an idle gap; and `quietHours` with a window that holds the clock of the run and one that does not. Each R35 case records the OSC strings and the bell of the step events, not only the rows. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each value of `preferredNotifChannel`, when a permission prompt waits or the shell has waited for input for `messageIdleNotifThresholdMs`, then Ryuzi writes the sequences and the bell of AC1's recording for that value, with the title `Ryuzi` where the reference's default title is the product name (ADR 0003). Given `notifications_disabled` or a value outside the list, then Ryuzi writes nothing. Given `auto`, then the channel follows the terminal identity as the recording shows. Verify: a test at the AS2 seam compares the OSC strings and bells of AC1's recordings.
- [ ] AC3 Given `RYUZI_DISABLE_NOTIFICATION_PRESENCE_CHECK` is set (ADR 0004 names the comparator's `CLAUDE_CODE_DISABLE_NOTIFICATION_PRESENCE_CHECK` so; Ryuzi never reads the `CLAUDE_CODE_` name), then Ryuzi behaves as AC1's recording shows for that variable. Verify: a test at the AS2 seam sets the Ryuzi name and compares the recording.
- [ ] AC4 Given `companyAnnouncements` with one entry, then the startup screen shows it as AC1's recording shows. Given several entries, then one of them shows at each launch. Verify: a test at the AS2 seam compares the rows of AC1's recordings at 120x40 and, after a resize step, at 80x24.
- [ ] AC5 Given `breakReminder` or `quietHours`, then the nudge shows after the interval, after the quiet-hours window opens, and not again as AC1's recordings show. Elapsed times and clock text are compared by the timed rules of `research/register.md`, not as fixed values. Verify: a test at the AS2 seam with a controlled clock compares the rows of AC1's recordings.
- [ ] AC6 The ledger rows of R35, R37 and R38 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Notification sequences come from the capture's `events.jsonl` and `raw.vt`. Settings and files a key or command writes are also observed at AS4, through the profile after exit. The harness fixes the screen at 120x40, so a width case is recorded by a resize step inside the launch.

## Scope

Owns: terminal/notifications.
Touches shared: none.
Out of scope: Push notifications to the mobile app (40); the notifications that other families' events raise (`auth_success`, `elicitation_dialog`, `agent_needs_input`, `agent_completed` and the other types in the reference's list), which their families add to the channel built here; the Notification hook that runs before a notification (F10); `inputNeededNotifEnabled` and `agentPushNotifEnabled` (40).

## Hints (may be stale)

The channel choice is in `chunk-f4q75yjh.js`: the setting's values are in `chunk-ne5qp8e0.js`, the default is `auto`, and `auto` reads the terminal's name. `messageIdleNotifThresholdMs` is read in `chunk-7efwbsvy.js` and defaults to 60000 in `chunk-48dbct1s.js`. The break reminder's defaults are 30 minutes for `intervalMinutes` and 10 for `breakThresholdMinutes` (`chunk-w5hzhzjk.js`). Both nudge settings are marked `@internal` there.

## Open questions

None.
