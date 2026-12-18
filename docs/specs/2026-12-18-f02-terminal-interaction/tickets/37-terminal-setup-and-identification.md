---
id: f02-terminal-interaction/37
type: story
title: "/terminal-setup installs the newline binding and the terminal is identified"
status: ready-for-agent
blocked_by: []
covers: [R63, R64]
areas: [terminal/setup-and-identification]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: /terminal-setup installs the newline binding and the terminal is identified

## Outcome

`/terminal-setup` installs the terminal's newline key binding and the related terminal settings, with the terminal's own wording. The terminal is identified from its environment variables, which choose its key encodings, colours, images and notification channel. Demo path: With the terminal's variables set to VS Code's, run `/terminal-setup` and see VS Code's `keybindings.json` under the test's `APPDATA` change; with Windows Terminal's, see the message that names it.

## Why

R63 is unmeasured: nothing records `/terminal-setup`; Ryuzi lists it and does nothing on Enter. R64 is unmeasured: nothing records how the terminal variables change the screen, and Ryuzi reads none of them. The identity this ticket builds is what the notification channel of 35 chooses by. Spec: f02-terminal-interaction R63, R64.

## Interfaces

Consumes (exists at this ticket's base):
- The `/terminal-setup` entry that the command menu lists and that does nothing on Enter (existing).
Produces (exact, because other tickets build on it):
- The terminal identity: the name of the terminal that the environment variables give, or none. It is one of the names that AC1's table lists, as the reference's function names them (for example `iTerm.app`, `kitty`, `ghostty`, `Apple_Terminal`, `windows-terminal`, `WarpTerminal`, `WezTerm`, `vscode`, `cursor`, `windsurf`, `alacritty`, `zed`, `tmux`, `screen`).

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R63 and R64 is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. The cases are one launch for each terminal identity that the case can set through environment variables on Windows, with `/terminal-setup` typed in the command menu and then run. The recording notes the menu's description row, the output rows, the files the command wrote under the run's `APPDATA` and `USERPROFILE`, and the `shiftEnterKeyBindingInstalled` state of the global state file. A table lists the variables set for each case, and a second table lists pairs of variables set together. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each identity of AC1's table, when `/terminal-setup` runs, then the output rows, the files written and the global state equal the recording, and every sentence the reference words for the terminal is kept, with the product name substituted (ADR 0003: for example `restart Ryuzi`). Verify: a test at the AS2 seam compares the rows and the files of AC1's recordings at 120x40 and, after a resize step, at 80x24, with a temporary home as the profile.
- [ ] AC3 Given the variables of each row of AC1's table, then the terminal identity equals the recorded one, and the menu's description row of `/terminal-setup` equals the recording. Given two variables set together, then the identity is the one of the reference's order (`RE` in `chunk-gw03y702.js`: for example `CURSOR_TRACE_ID` before `TERM_PROGRAM` before `TMUX` before `WT_SESSION`). Verify: a unit test of the identity over both tables, and a test at the AS2 seam of the description row.
- [ ] AC4 The ledger rows of R63 and R64 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit. The recordings run under the harness's fresh home, so the command writes nothing under the user's real home. The test gives Ryuzi a temporary `APPDATA` and `USERPROFILE` and never touches another program's real settings.

## Scope

Owns: terminal/setup-and-identification.
Touches shared: none.
Out of scope: the effects of the identity on key encodings (02), images (09), colours (20) and the notification channel (35); the branches that the reference runs only on macOS (Apple Terminal's `defaults` and `osascript` steps and the iTerm2 clipboard setting), which lie outside the Windows release claim (product-parity D7, D16, D36); an answer to the terminal's queries that the harness cannot give, such as Windows Terminal's reply to the kitty keyboard query (`replies` offers only `none` and `cursor`).

## Hints (may be stale)

By static reading, the reference's identity comes from the ordered list in `chunk-gw03y702.js` (function `RE`), and the install steps by terminal from `chunk-vd2jpngb.js` (function `FHs`: VS Code, Cursor and Windsurf, Alacritty, Zed). Ghostty, Kitty, Warp, WezTerm, iTerm2 and Windows Terminal get a message that Shift+Enter works natively, or, for a Windows Terminal that does not answer the kitty keyboard query, a message that it needs version 1.25. The menu description changes with the terminal (`chunk-apeq4vjx.js`).

## Open questions

None.
