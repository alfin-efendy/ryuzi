# Customize keyboard shortcuts by focus context

ID: P59
Status: ready-for-agent
Milestone: Terminal customization
Families: F02, F03, F09, F13
Seams: S2, S4, S5, S6
Requires gates: D0, M1
Predecessors: P03, P04
Blocked by: [Entry clearance](../spec.md#how-to-verify-each-entry) for delivery. Actual editor handoff needs an isolated host under [P39](../../full-product/issues/53-use-a-local-terminal-or-clipboard-integration.md).
Clearance: pending
Integrated: pending

## Reference

The [command list](../../../fixtures/discovery/slash-menu-120x40.json) exposes `/keybindings`. The [menu keys](../../../fixtures/discovery/menu-keys-80x24.json) and [exit paths](../../../fixtures/terminal/exit-paths.json) provide default behavior to preserve.

Inspect `chunk-e0p5w7mr.js` for template creation, `chunk-z0vtgbmd.js` for defaults and reserved keys, and `chunk-xp3vtj82.js` for loading, validation and resolution. Extend C02, C03, C09 and C13 at S2, S4–S6.

## Acceptance

- [ ] Run `/keybindings` twice with a recording editor. The first run creates a template at the profile's `keybindings.json`. Edit it before the second run. Verify the same path opens and the edited bytes survive. Check the reported path and result when the editor fails.
- [ ] Load a top-level `bindings` array of blocks with `context` and `bindings`. Remap `chat:newline`, unbind a default with `null` and leave another shortcut untouched. Verify all three in the running Session and after restart.
- [ ] Assign the same key in `Chat` and `Autocomplete`. Open and dismiss the menu. Compare the winning action, displayed hints and draft before and after each transition. Repeat with `Global`, `Settings` and [ThemePicker](03-theme.md). Each keystroke triggers at most one action.
- [ ] Bind a two-stroke chord. Test completion, a wrong second key, timeout, Esc and loss of focus. Verify pending input cannot submit a prompt in another context.
- [ ] Compare diagnostics and active bindings after malformed JSON, duplicate mappings, unknown contexts or actions and attempts to remap Ctrl+C or Ctrl+D. Exercise file repair, removal and safe mode. Verify interrupt and exit still work.

## Comments

Trace input from the [key parser](../../../src/adapters/input/tui/keys.rs) to the [composer](../../../src/adapters/input/tui/composer.rs). Check shortcut priority with [Vim](05-vim.md) separately from normal editing.
