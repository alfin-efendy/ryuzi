---
id: f02-terminal-interaction/109
type: task
title: "Share the terminal helpers that are written twice"
status: ready-for-agent
blocked_by: []
covers: []
areas: [terminal/shared-helpers]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 109: Share the terminal helpers that are written twice

## Outcome

Each of these rules has one place in the code: the bindings in force, the spelling of a key hint, the label of a Mermaid drawing, a coordinate's sign and JavaScript's trim. The screen, the hints and the settings stay the same.

## Why

The second final review found the same function under two names, two writers of key hints, two lint exceptions and helpers written again. A later change could reach one copy and miss the other. Evidence: polish 9 of the spec verdict and polish 4 to 7 of the standards verdict. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes (exists at this ticket's base):
- The functions named in the criteria and the tests that pin their output (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 `Composer` has one function that returns the bindings in force, in place of `key_table` and `list_table` in `composer/hints_paste.rs`. Verify: a search finds one of the two names and no other function with that body. `terminal_keybindings` and `terminal_questions` pass.
- [ ] AC2 `keybindings.rs` has one writer for a chord, in place of `written` and `chord_written`. The three spellings that exist are its styles: a dialog hint keeps `meta` and `cmd` and writes `space` and `tab`, the Chat notice uses the platform's names, and a list or lesson hint writes `alt`, `super`, `Space` and `Tab`. Verify: write the output of `names`, `named`, `hint_keys` and `hint_pair` for every default binding in every context before the change, and compare it after.
- [ ] AC3 `choose_masked` and `list_rows` in `resume.rs` take a context struct each, or one between them, and both `#[allow(clippy::too_many_arguments)]` are gone. Verify: Clippy passes without a new exception, and the resume tests of `terminal_sessions` pass.
- [ ] AC4 `mermaid` offers one check of whether a row is a drawing's label, built from `Kind::name`. `classic_reply_rows` in `view.rs` uses it in place of the strings `mermaid`, `mermaid · flowchart` and `mermaid · sequence diagram`. Verify: a unit test asks it about the label of every `Kind`, the bare label and an ordinary row. The `mermaid_*_classic_*` cases of `terminal_theme` pass.
- [ ] AC5 `mermaid` has one `signed`, in place of those in `mermaid/flow/layout.rs` and `mermaid/sequence.rs`. Verify: the Mermaid tests pass and a search finds one definition.
- [ ] AC6 One helper does JavaScript's trim, which removes U+FEFF and keeps U+0085. `hides_path` in `building.rs`, `trimmed` in `composer/editor_helpers.rs`, `info` in `markdown.rs` and `trim` in `mermaid/text.rs` use it. Verify: a table test with U+FEFF, U+0085, U+00A0, U+3000 and an ordinary space at both ends. The existing tests of the four callers pass unchanged.
- [ ] AC7 The comment of `controlled` in `mermaid.rs` says what the function does now, because both kinds draw. Verify: read the comment against its callers in `mermaid/tests.rs`.
- [ ] AC8 No terminal test target changes. `terminal_keybindings`, `terminal_questions`, `terminal_theme`, `terminal_sessions`, `terminal_powerup`, `terminal_composer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.

## Test seam

The existing adapter and terminal tests, run before and after. Nothing is recorded, because no behaviour changes.

## Scope

Owns: terminal/shared-helpers.
Changes most: `written` and `chord_written` in `keybindings.rs`.
Touches shared: `classic_reply_rows` in `view.rs`, `choose_masked` and `list_rows` in `resume.rs`, and the four trims.
Out of scope: the trim in `footer.rs`, which first drops control characters, any new spelling of a key, and the opener (104).

## Hints (may be stale)

The comment above `written` names the reference's functions for two of the styles: `vNa` for dialogs and `Kn` for the notice. `hint_keys` names `TUs` for the third.

## Open questions

None.
