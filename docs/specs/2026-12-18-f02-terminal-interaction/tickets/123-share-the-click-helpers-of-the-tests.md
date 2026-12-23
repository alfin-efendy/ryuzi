---
id: f02-terminal-interaction/123
type: task
title: "Share the click helpers of the tests"
status: ready-for-agent
blocked_by: [112, 122]
covers: []
areas: [terminal/click-test-helpers]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 123: Share the click helpers of the tests

## Outcome

The tests build a mouse report, a click and a queue of replies in one place each. Escape bytes in Rust sources are written as `\x1b`. The shell no longer asks whether it runs under a test. The product's behaviour stays the same.

## Why

Tickets 106 to 108 each brought their own click helpers. A raw escape byte in a source file is invisible in a review and can be lost in an editor. `reply_links.rs` contains a panic that only a test build compiles, so the tests run other code than the product does. Evidence: polish 2 to 5 of the standards verdict in the third final review. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes:
- Every dialog with clickable options fills `Options` while it draws. (from 122)
- The click tests in `apps/cli/tests/common/` and in `tui/tests/` (existing).

Produces:
- One builder for SGR mouse reports in `apps/cli/tests/common/`. (for 125)

## Acceptance criteria

- [ ] AC1 The terminal tests have one builder for an SGR mouse report, in place of those in `prompt_clicks.rs`, `dialog_clicks.rs`, `terminal_selection.rs` and `terminal_scrolling.rs`. Verify: a search for the start of such a report finds one builder, and a unit test compares it with the four old results for a press, a drag, a release and the wheel.
- [ ] AC2 `dialog_clicks.rs` and `prompt_clicks.rs` queue their replies through one helper, in place of `exit`, `replies` and the loop in `replay`. Verify: a search finds one.
- [ ] AC3 The adapter tests have one helper for a click on a cell and one for a click on a text, used by `dialog_clicks.rs` and `option_clicks.rs`. Verify: a search finds one definition of each.
- [ ] AC4 No Rust source holds a raw escape byte. Verify: a search of `apps/` and `crates/` for the byte 0x1B finds no `.rs` file, and the changed strings are equal to the old ones.
- [ ] AC5 `highlight/edit.rs` uses `javascript::space` in place of its own `js_space`. The trim in `footer.rs` uses `javascript::trim` only if both remove the same characters. Verify: a table test with U+FEFF, U+0085, U+00A0 and U+3000 before and after. If the two trims differ, `footer.rs` keeps its own and a comment names the difference.
- [ ] AC6 `reply_links.rs` contains no `cfg!(test)`. The shell that the tests build gets an opener that fails the test when it is called without a stand-in. Verify: a test shows that this opener fails when a link is clicked, and no test opens a browser.
- [ ] AC7 This ticket changes the terminal test targets that use the helpers: `terminal_selection`, `terminal_scrolling`, `terminal_questions` and any other target that includes one of the two click modules. No expectation changes. `terminal_footer`, `terminal_reply_links` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results, with the number of tests before and after.

## Test seam

The existing adapter and terminal tests, run before and after, on conhost at 120x40 (ADRs 0001 and 0083). Nothing is recorded, because no behaviour changes.

## Scope

Owns: terminal/click-test-helpers.
Changes most: `apps/cli/tests/common/dialog_clicks.rs` and `apps/cli/tests/common/prompt_clicks.rs`.
Touches shared: `reply_links.rs`, `highlight/edit.rs`, `footer.rs`, and the sources that hold raw escape bytes.
Out of scope: how the tests wait (124 and 125).

## Hints (may be stale)

Reports are built at `prompt_clicks.rs:131`, `dialog_clicks.rs:160`, `terminal_selection.rs:1679` and `terminal_scrolling.rs:1074`. Raw escape bytes stand in `tui/tests/option_clicks.rs`, `tui/tests/pointer.rs`, `terminal_selection.rs`, `shell.rs` and `view.rs`. The panic is at `reply_links.rs:25` and `js_space` at `highlight/edit.rs:1086`.

## Open questions

None.
