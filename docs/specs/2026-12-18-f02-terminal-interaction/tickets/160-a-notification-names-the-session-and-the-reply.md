---
id: f02-terminal-interaction/160
type: story
title: "A desktop notification names the Session and the start of the reply"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [terminal/notification-text]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 160: A desktop notification names the Session and the start of the reply

## Outcome

A notification says which Session is done and how its reply begins. Demo path: set `preferredNotifChannel` to `iterm2`, name the Session `release notes`, let a Turn end while the window is away, and read the sequence that the terminal gets.

## Why

The changelog of 2.1.353 says "Changed desktop notifications on most claude.ai accounts to show the session's name and the start of Claude's reply; to hide them, turn off \"Show previews in local notifications\" in `/config`". The strings of 2.1.358 hold that label and the key `showNotificationPreviews`. The reference limits it to most accounts of its vendor. The effect itself is local, so Ryuzi has it for every Provider (product-parity/D1). Spec: f02-terminal-interaction R35.

## Interfaces

Consumes (exists at this ticket's base):
- The channels and the moments of a notification (`apps/cli/src/adapters/input/tui/terminal/notify.rs`, existing), the Session's name and the Turn's reply.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, without a sign-in, with `showNotificationPreviews` unset, true and false, in a named and an unnamed Session, when a Turn ends and when a prompt waits, for each channel, then the sequences are recorded. Verify: the new fixture tests/fixtures/terminal/notification-previews-120x40.json exists, names the reference build, and `make docs-check` accepts it. Where the previews need an account, the fixture records the text without them, and its `coverage` says that the form with them was not seen.
- [ ] AC2 Given a Turn that ended, then the title holds the Session's name and the text the start of the reply, in the recorded form. Where AC1 could not see that form, the title is the Session's name or else the product's, and the text is the reply's first line without Markdown signs, cut to 100 cells with `…`. The test pins it, and the ledger says that it follows the changelog and not a recording. Verify: a test at the terminal seam for each channel.
- [ ] AC3 Given a waiting prompt, then the text says what waits, as today. Verify: the existing tests pass.
- [ ] AC4 Given `showNotificationPreviews: false` in the user settings, then the notification has the text of today. A project's settings cannot turn the previews on. Verify: a test with each file.
- [ ] AC5 Control characters, line breaks and the end sequence of a channel never reach the terminal from a reply or a name, and a known credential in the reply is masked. Verify: a unit test with such a reply.
- [ ] AC6 The ledger row of R35 cites the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: terminal/notification-text.
Touches shared: the settings reader (one key). The row of `/config` comes with f09-settings-and-policy/24.
Out of scope: push to a phone (R36).

## Open questions

None.
