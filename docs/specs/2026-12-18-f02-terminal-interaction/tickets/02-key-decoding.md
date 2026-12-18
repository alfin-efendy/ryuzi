---
id: f02-terminal-interaction/02
type: story
title: "Keys are decoded as the reference decodes them"
status: ready-for-agent
blocked_by: []
covers: [R56]
areas: [input/key-decoding]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Keys are decoded as the reference decodes them

## Outcome

The key reader decodes the two key encodings that the shell asks the terminal for, the kitty keyboard protocol (`CSI <code> u`) and modifyOtherKeys (`CSI 27 ; <modifiers> ; <code> ~`), and it reads AltGr text as the reference does. Each decoded key states its name and its modifiers. Demo path: in the shell at 120x40, write `CSI 64 ; 7 u` and then `CSI 106 ; 5 u`, and compare the draft rows and the cursor with the recording of the reference.

## Why

R56 is partial: the lone Esc hold and the Esc pairs are compared by tests, but the reader decodes only `CSI 13 ; <modifier> u` from the kitty encoding, ignores every other `CSI ... u` and `CSI 27 ; ... ~`, and has no AltGr rule. Ticket 03 needs the modifiers to match a key against a pattern such as `ctrl+shift+b` or `meta+p`. Spec: f02-terminal-interaction R56.

## Interfaces

Consumes (exists at this ticket's base):
- The key parser and its Esc hold (existing). It reports a fixed set of keys without modifiers. The shell asks the terminal for kitty flags 5 and modifyOtherKeys 2 at start (existing).
Produces (exact, because 03 and every ticket that binds a key build on it):
- A decoded key states the name the reference gives it (chunk-ajg1nr7c.js, `A`, `j`): a lowercase printable character (`a`, `_`, `]`), or `return`, `enter`, `escape`, `tab`, `backspace`, `delete`, `space`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `insert`, `f1` to `f12`, `wheelup` or `wheeldown`.
- A decoded key states four modifier flags: `ctrl`, `meta` (Alt, and a key that follows an Esc within the hold), `shift` and `super` (Cmd).
- A key that the shell acts on today still reaches the handler that acts on it, with the same effect.

## Acceptance criteria

- [ ] AC1 The reference's decoding of the two encodings and of AltGr text is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`, with the keys written by the harness's `raw` step. The recording covers at least these cases: `CSI 106;5u`, `CSI 104;5u`, `CSI 109;5u`, `CSI 105;5u`, `CSI 91;5u`, `CSI 98;3u`, `CSI 107;9u`, `CSI 13;2u`, `CSI 27;5;106~`, and `CSI 64;7u` and `CSI 97;7u` each with the AltGr variable unset (the harness sets `WT_SESSION`), set to `1` and set to `0`. Each case shows the draft rows and the drawn cursor after the keys. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each sequence of AC1, when the parser reads it, then it reports the key the reference reports. For example `CSI 106;5u` is `j` with `ctrl`, `CSI 104;5u` is `backspace` with no modifier, `CSI 109;5u` is `return`, `CSI 105;5u` is `tab`, `CSI 91;5u` is `escape`, `CSI 98;3u` is `b` with `meta`, `CSI 107;9u` is `k` with `super`, and `CSI 27;5;106~` is `j` with `ctrl`. The values come from chunk-ajg1nr7c.js (`A`, `Q`, `j`, `F`) and are checked against the recording. Verify: unit test of the key parser in `keys.rs`.
- [ ] AC3 Given a key with `ctrl` and `meta`, no `super`, and a printable code (33 to 126, or 160 to 55295), when `RYUZI_ALTGR_AS_TEXT` is one of `1`, `true`, `yes` or `on` (any case), then the key is the character as text. When the variable is one of `0`, `false`, `no` or `off`, or it is unset and `WT_SESSION` is unset, then it is never text. When the variable is unset and `WT_SESSION` is set, then it is text unless the character is a letter or a digit. The rule is chunk-ajg1nr7c.js `Ze` and `Z`. Verify: unit test of the key parser for each of the three states, with the variable set by the test under Ryuzi's name (ADR 0004), and an AS2 test that compares the recording of AC1.
- [ ] AC4 Given the recording of AC1, when the pseudo-console test sends the same bytes at 120x40, then the draft rows and the drawn cursor after each case equal the recording's. Verify: AS2 test.
- [ ] AC5 The ledger row of R56 in `ledger.md` reads state `delivered`, names the new tests as proof and has no gap, and `index.md` is regenerated. Verify: read the row; `make docs-check` prints no failure; `make docs-index` leaves no change.

## Test seam

Guards, true before the work and kept: the tests the ledger row of R56 names (`lone_esc_hold_and_meta_pairs`, `esc_pairs_and_the_keys_after_esc`, `more_keys_after_esc`, `only_measured_keys_join_a_held_escape`) still pass.

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The harness records at 120x40, so the new comparison is at 120x40. Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- A kitty sequence with the optional fields (`CSI 97:65:97;2u`: code, shifted code, base code) names the key as the reference does.
- A kitty key-up or repeat event is read as the reference reads it (the event type after a colon in the modifier field).

## Scope

Owns: input/key-decoding.
Touches shared: none.
Out of scope: The action table and the default keys (03, 04). The win32-input-mode records (`CSI ... _`, chunk-ajg1nr7c.js `q`): the shell does not ask for mode 9001, so conhost passes the app xterm sequences.

## Hints (may be stale)

The reference reads keys in chunk-ajg1nr7c.js: the regular expressions `C` (kitty) and `U` (modifyOtherKeys), the functions `A` (one key), `Q` (the Ctrl+H, M, I and [ forms) and `Z` (AltGr). Ryuzi's parser is `apps/cli/src/adapters/input/tui/keys.rs`; pseudo-console tests are `apps/cli/tests/terminal_composer.rs` and its siblings, which are `#[ignore]` and run with `cargo test -p ryuzi --test terminal_composer -- --ignored`.

## Open questions

None.
