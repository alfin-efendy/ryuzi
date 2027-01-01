---
id: f02-terminal-interaction/152
type: story
title: "A new menu takes keys and clicks as soon as the reference's does"
status: ready-for-agent
blocked_by: []
covers: [R8, R22, R65]
areas: [dialogs/settle-times]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 152: A new menu takes keys and clicks as soon as the reference's does

## Outcome

A key or click just after a menu opened counts when the reference counts it, and Enter pressed to send a message at the start never answers the fullscreen offer. Demo path: type `hello` and Enter before the offer of the fullscreen renderer is drawn. The offer waits for its own answer and `hello` is in the draft.

## Why

Two entries of the changelog change what 2.1.337 did and Ryuzi copied. 2.1.339: "Fixed more menus, lists and forms ignoring keys and clicks just after they open, and background sessions on Windows doing the same". 2.1.347: "Fixed Enter, pressed to send a message at startup, accepting the offer to try fullscreen instead, which restarted Claude Code and lost the message". Ryuzi drops clicks for 300 ms, keys of a yes-or-no question for 150 to 250 ms and both for 500 ms at a trust question (`option_clicks.rs`, `yes_no.rs`, `permissions.rs`). The risk is high: a time that is too short lets a key that was meant for the draft approve an Action. Spec: f02-terminal-interaction R8, R22, R65.

## Interfaces

Consumes (exists at this ticket's base):
- The settle times of each dialog and the read times of keys and clicks (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a digit, Enter, Esc and a click are written 20, 100, 160, 260, 310 and 510 ms after the first frame of a permission prompt, a question, a plan, the trust question, `/model`, `/theme`, `/permissions`, `/resume`, `/help`, a list that opened from a panel, and a prompt in an attached background Session, then which of them counted is recorded. Verify: the new fixture tests/fixtures/terminal/settle-times-2.1.358-120x40.json exists, names the reference build, and `make docs-check` accepts it. Each case runs three times, and the fixture says where the runs differ.
- [ ] AC2 Given each screen, then Ryuzi drops and takes the key and the click at the recorded times. Verify: tests at the adapter seam with a controlled clock one millisecond before and at each limit that the source or the recording gives.
- [ ] AC3 Given text and Enter written before the fullscreen offer, the theme picker, the trust question and the key question are drawn, then what answers, what is dropped and what reaches the draft is the recorded outcome, and the offer is never accepted by an Enter that was read before its first frame. Verify: a case for each in the fixture, and a test at the terminal seam.
- [ ] AC4 No key or click that was read before a permission prompt's first frame approves an Action. Verify: the existing tests pass, and one test goes through every prompt that can approve.
- [ ] AC5 Where the recording shows no wait for a menu that approves nothing, Ryuzi has none. Verify: the same tests.
- [ ] AC6 The ledger rows of R8, R22 and R65 cite the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. The harness writes the keys at fixed times after the screen shows the dialog.

## Scope

Owns: dialogs/settle-times.
Touches shared: every dialog's settle time.
Out of scope: a prompt that waits while the draft holds text (F08).

## Open questions

None.
