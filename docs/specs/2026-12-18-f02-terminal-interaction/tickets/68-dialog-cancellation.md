---
id: f02-terminal-interaction/68
type: story
title: "Ctrl+C asks before cancelling a dialog and Esc cancels at once"
status: ready-for-agent
blocked_by: [04]
covers: [R57]
areas: [input/dialog-cancellation]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 68: Ctrl+C asks before cancelling a dialog and Esc cancels at once

## Outcome

Demo path: Open `/theme`, move the highlight and press Ctrl+C. The preview stays open with `Press Ctrl-C again to cancel`. Let the hint expire. Press Ctrl+C twice within 800 ms to dismiss the picker. Reopen it and press Esc once. Both cancellations restore the saved theme and leave the Session open.

## Why

The shell turns Ctrl+C into Esc for most panels and can arm its own exit at the same time. A press that keeps a dialog open must visibly acknowledge the key every time. Spec: f02-terminal-interaction R57.

## Interfaces

Consumes (exists at this ticket's base):
- The action table with the Confirmation context of `g8` and the reserved keys (from 04).
- The shell's input read times, frame deadlines, dialog handlers and fullscreen offer recording (existing).

Produces:
- One terminal component per the owner's ruling of 2026-12-17. The focused dialog supplies the cancel action and hint verb. The component takes the resolved action and read time, exposes the pending hint and expiry, and calls the dialog's action once on cancellation.
- Tickets 38 and 52 use the same component for AskUserQuestion as they add pages, previews and notes. Pass through the question's own cancellation where AC1 shows it. Keep page guards and answer handling with the question. Exercise the existing question here without waiting for either ticket.

## Acceptance criteria

- [ ] AC1 Record `dialog-cancellation-120x40.json` from build 2.1.337 through the stock harness at 120x40 in fullscreen and classic (`tui` set to `"default"`). For each reachable shared dialog below, start each sequence from an unarmed dialog. Record one Ctrl+C through expiry, two inside 800 ms, two with the second after expiry, and Esc alone. Include the shared panels with their own Esc handlers. Record one Ctrl+C on at least one exit screen and one custom screen in each renderer. Include the background exit prompt and AskUserQuestion where reachable. Keep the build, settings, inputs, times and evidence id. After each press and expiry, keep the hint row text and cell styles, focus and dialog state. Record whether the shell shows `Press Ctrl-C again to exit` (R59). Verify: inspect the fixture against this matrix. Name every unreachable dialog and renderer in `coverage` with the reason and source symbol. Build those cases from source. A recording wins over this ticket.
- [ ] AC2 All shared dialogs, including the fullscreen offer, use the same component. The first Ctrl+C keeps focus and shows the recorded hint in place of the normal guide. Expiry restores the guide without another key. A late press arms again. A second press within 800 ms runs the dialog's cancel, close or back action once. Esc cancels immediately, including while armed. Use the panel’s recorded guide and Esc action for the local variants. Verify: inspect the diff for a single timer and hint implementation replacing the offer’s copy. Compare AS2 rows, styles and resulting state with AC1 and the offer's `ma-ctrlc` frames. Test the clock before, at and after expiry. At exactly 800 ms a second press counts only while the timer is still pending (`Yle`).
- [ ] AC3 Focus Confirmation for shared dialogs and dispatch through the action table before the panel fallback. Esc resolves to `confirm:no` by default. Route Global `app:interrupt` to the dialog. Preserve local bindings for nested controls and panels that supply their own Esc action. Restore the previous focus on dismissal. Verify: test dispatch with default bindings and with `confirm:no` moved to a free key in the table. Only the new binding invokes that action. Use the table seam available before 05 so the same lookup accepts 05’s rebinding. Ctrl+C stays reserved.
- [ ] AC4 A shared dialog's presses neither arm nor consume the shell's exit, stop a Turn nor leak into a reopened dialog. Match each control screen's AC1 response and keep its separate exit or local action. Verify: compare AS2 and dispatch tests with a draft, a running Turn, a pending hint followed by Esc and a fresh dialog. Check both legacy and kitty input and the first Ctrl+C back at the composer. Keep Ctrl+D independent.
- [ ] AC5 In each renderer run seven fresh launches of `/theme` for one press and seven more for a pair inside 800 ms. Require the hint on every first press, the picker still open after every expiry and cancellation on every pair. Verify: use `wait_for` for the picker and hint, `wait_gone` for the hint, then check the restored guide or dismissed picker and composer. Check the input times of each pair. Sleep only to cross the window. Any miss fails the test.
- [ ] AC6 Update R57's state and proof with the fixture and tests. Describe any remaining differences and retain other gaps and their tickets. Regenerate `index.md`. Verify: inspect the cited tests and run `make docs-check`.

## Test seam

Use AS2 on conhost under `tools/conpty-capture/` (ADR 0001). Keep the new recording under `tests/fixtures/terminal/`. Use a mock Provider for Turn cases. Keep the existing fullscreen offer test green. Compare source-only cases at the dispatch and frame seams.

## Scope

Owns: input/dialog-cancellation.
Touches shared: the shell's action dispatch, panel input, timer and hint row.
Out of scope: the keybindings file (05), changing the shell's exit rule (R59), stopping background work by chord (60), new screens and changes to what a dialog answer does.

## Hints (may be stale)

Start at `apps/cli/src/adapters/input/tui/`. See `shell.rs` (`focused_contexts`, `bind`, `read_input`), `keybindings.rs`, `conversation.rs` (`Panel`, `switch_interrupt`), `conversation/key_handling.rs` and `conversation/poll.rs`. The offer has its own timer. The Model switch already draws a cancel hint but uses the composer's interrupt state.

Reference locations below use `chunk-<id>.js`. In `4kww8cxy`, `Ke` selects `be` for a cancel callback. It uses `vzy3971b` `wJn` and `CUs` for separate interrupt and exit keys, and `9s2a9ah9` `Yle` with `gFo=800`. The default verb is `cancel` (`Press Ctrl-C again to cancel`, offer frame `key-c1`). An explicit verb replaces it. A null `escapeAction` means `close` and leaves Esc and the guide to the panel. A false `onCancel` disables the shared handlers unless exit is forced. A null callback selects `ve`.

### Shared cancellation

| Screen in Ryuzi | Reference call site |
|---|---|
| Fullscreen offer (`fullscreen_offer.rs`, classic launch) | `7efwbsvy` `twe` |
| Theme list (`theme.rs`) | `k4y2synw` `bUt` outside the intro |
| Effort slider (`effort_panel.rs`) and Model switch confirmation (`conversation/panels.rs` `switch_rows`) | `fp9mjxg8` `vo`, `yo` and `7efwbsvy` `YIe` |
| Export destination and overwrite (`export.rs`) | `6wm56x2x` `T`, overwrite goes back |
| Rewind message list and active summary (`rewind.rs`) | `7efwbsvy` `Sve`, when `Pl` supplies the callback |
| Background Task list and detail (`background_panel.rs`) | `rn5fv340` `Ls`, `Gn` via `cfjx0z9n` `Dee`, and `7efwbsvy` `_Do` |
| Memory selector (`memory.rs`) and Hooks list and detail (`hooks_panel.rs`) | `tbb2gk8r` `Cn`, `7wqc32pa` `Qo`, `xe` via `q9sxx5ap` `BN` |
| MCP servers, details and tools (`mcp_panel.rs`) | `kf28j7bm` `gn`, `z1mp3hbr` `K0o`, `su`, `nu`, `Ua` |
| Rule destination, delete and directory removal (`permissions.rs`) | `tghfrfc6` `Tn` via `7efwbsvy` `NTe`, `Di` and `_n` via `ck6vdy5z` `VT` |

### Shared Ctrl+C with local Esc or guide

| Screen in Ryuzi | Reference call site |
|---|---|
| Help (`help.rs`), Status, Config, Usage and Stats (`status.rs`), Permissions tabs (`permissions.rs`), Plugins (`plugin_panel.rs`) | `xxpfngx5` `Xj` takes discard or close from `fzk5qmt5` `P`, `d1n3ca8w` `Ilt`, `tghfrfc6` `Fi` and `z1mp3hbr` `If`. Check Help dismissal, Settings search and discard separately. |
| Standalone Model picker and filter (`model_picker.rs`) | `7efwbsvy` `mkt` with `escapeAction:null` and Select cancellation. The hook wait uses `t9` with a direct interrupt (`kz6ya820` `Zo`). |
| Skills (`skill_panel.rs`) | `0qyk3mjm` `ze` with Settings keys. `Be` and the empty list via `8qzz1w8f` `gk` use explicit close. |
| In-session resume list and rename (`resume.rs` `choose_masked`) | `nba0gj6y` passes `pressAgainAction:"close"` to `a0n7jvjg` `E0o`. Preview uses `yh` separately. |

### Exit on interrupt

- Background exit confirmation (`background_exit.rs`) uses `7efwbsvy` `Rfe` with `exitOnCtrlCD` true. Ryuzi currently treats one press as Stay. Check this separately from the Task list.
- Rewind with a message selected (`rewind.rs`) uses `7efwbsvy` `Sve` and `yh` outside summarization. A pending restore can intercept the key through `t9` to stop waiting.
- Startup resume (`resume.rs`) uses `a0n7jvjg` `E0o` with default exit. MCP stdio reconnect (`mcp_panel.rs`) uses `z1mp3hbr` `su` and `Ikt` with forced exit.
- First-run theme, API key and security notes (`onboarding.rs`) use `98y7xn1b` `Et` with `yh` and the API key exit override `$z` around `nc8spxrb` `eNs`. Ryuzi routes bypass, trust, settings errors, API key, added directory, external imports and project MCP through `dialogs.rs` `dialog_key` and `Dialog::interrupt`. See `7cdkk51b` `TJt` for startup directory trust. Keep these startup exits separate.

### Custom handlers

- Action permission and plan approval (`conversation/key_handling.rs` and `plan.rs`) use `7efwbsvy` `eVt` and `mKt` via `9z2md7fs` `Vl` with null or false cancellation. Check running Turn dispatch in `7efwbsvy` `NCe`, `KH` and `pvo`. AskUserQuestion (`question.rs`) has its own answer path in `7efwbsvy` `Oqe`, `Mqe`, `Hde` and `jde`.
- Custom theme name and editor (`theme.rs`, `theme/editor.rs`) use `yrrzxwd3` `M`. Export filename and permission rule input use `1xv6egbk` `CP`. Directory input and choice in Permissions and `/add-dir` use `edc31d1t` `sTn`. All set `onCancel` false. In-session folder trust uses `7cdkk51b` `TJt` and `wzsfm6gq` `YXn`.
- Command, argument and mention menus (`composer/types.rs` `List`), shortcuts (`composer/setup.rs` `shortcut_input`) and detailed transcript (`shell.rs`) keep composer or Transcript routing. See `z0vtgbmd` `g8` Autocomplete, Chat and Transcript, and `7efwbsvy` `NCe`.
- Keep Ryuzi-specific paths local. Guard the memory viewer (`memory.rs`), reset credit choice and confirmation (`Panel::Status`), Combo builder (`combo_builder.rs`) and Provider sign-in (`connect.rs`). Guard masked key entry, accounts, account confirmation and history transfer in `Panel::Key`, `Accounts`, `Account`, `Transfer` and `dialogs.rs` (`ask`, `ask_transfer`). Do not infer a comparator recording for these.

### Test pointers

- `tests/fixtures/terminal/fullscreen-offer-120x40.json` `expected.cancel` and `apps/cli/tests/terminal_renderer.rs` `fullscreen_offer_ctrl_c_expires_or_cancels_without_exiting`.
- The seven fresh launches per sequence follow `apps/cli/tests/terminal_theme.rs` `theme_case` for the seven built-in themes. Use `apps/cli/tests/common/shell.rs` waits and the quick input steps in `terminal_keybindings.rs` `ctrl_c_stops_a_running_turn_without_arming_the_exit`. Revisit the one-press assertions in `apps/cli/src/adapters/input/tui/tests/shortcuts.rs` `running_turn_dialogs_get_control_c_first` against AC1.

## Open questions

None.
