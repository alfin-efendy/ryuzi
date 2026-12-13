# Edit a multiline draft in Vim mode

ID: P60
Status: ready-for-agent
Milestone: Terminal customization
Families: F02, F03, F05, F09
Seams: S2, S3, S4
Requires gates: D0, M1
Predecessors: P03, P04
Blocked by: [Entry clearance](../spec.md#how-to-verify-each-entry) for delivery. Only the custom shortcut check depends on [04](04-keybindings.md).
Clearance: pending
Integrated: pending

## Reference

The [hidden-command fixture](../../../fixtures/discovery/argument-rows-and-hidden-commands-120x40.json) shows no match for `/vim`. Preserve that result under [ADR 0038](../../../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md). Measure Enter separately from visibility.

Inspect `chunk-ysk8xgv5.js` for `Editor mode`, `chunk-d3cxpte3.js` for editing, `chunk-w5hzhzjk.js` for remaps and `chunk-7efwbsvy.js` for indicators. Extend C02, C03, C05 and C09 at S2–S4.

## Acceptance

- [ ] Open `Editor mode` in `/config` and switch `editorMode` from `normal` to `vim`. Compare the initial mode, cursor and saved setting after restart. Switch back and replay the [ordinary composer](../../../fixtures/terminal/composer-editing-120x40.json) cases.
- [ ] Type two lines. Use Esc, `i`, `v` and `V` to visit NORMAL, INSERT, VISUAL and VISUAL LINE. Compare cursor position, selection, mode indicator and resulting text after every key. Repeat across a soft wrap and a resize.
- [ ] Replay motions and counts (`h`, `j`, `k`, `l`, `2w`, `0`, `$`), then `dw`, `ci"`, `yy`, `p`, `x`, `u` and `.`. Check incomplete operators, empty lines, wide characters, combining marks and [paste placeholders](../../../fixtures/terminal/paste-placeholder-keys-120x40.json). Verify the final submitted text once at the recording Provider.
- [ ] Set `vimInsertModeRemaps` to `{"jj":"<Esc>"}`. Compare a fast pair, a pair across the one-second boundary, a lone prefix, pasted text and an invalid target. Verify normal editing ignores the mapping.
- [ ] Test Esc with a menu open, a visual selection active and a reply streaming. Compare against the [lone Esc hold](../../../fixtures/terminal/lone-esc-hold-120x40.json). Verify the focused action does not also interrupt or exit.
- [ ] Bind a shortcut that also has a Vim meaning. Compare which action wins in INSERT and NORMAL, then open a picker and verify the draft stays intact.

## Comments

Check [draft operations](../../../src/adapters/input/tui/draft.rs) and [composer focus](../../../src/adapters/input/tui/composer.rs). Setting `EDITOR=vim` only exercises the [external editor hint](../../../fixtures/terminal/editor-name-hint-120x40.json).
