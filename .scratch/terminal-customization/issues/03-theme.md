# Preview, save or cancel a terminal theme

ID: P58
Status: ready-for-agent
Milestone: Terminal customization
Families: F02, F03, F09, F10
Seams: S2, S4, S5
Requires gates: D0, M1
Predecessors: P02, P03, P04
Blocked by: [Entry clearance](../spec.md#how-to-verify-each-entry) for delivery. Plugin themes depend on [P28](../../full-product/issues/42-install-and-remove-a-project-owned-plugin.md).
Clearance: pending
Integrated: pending

## Reference

Start with the first-run picker at [120x40](../../../fixtures/terminal/first-run-120x40.json) and [80x24](../../../fixtures/terminal/first-run-80x24.json). The [menu keys](../../../fixtures/discovery/menu-keys-120x40.json) and [picker dismissal](../../../fixtures/terminal/esc-in-pickers-120x40.json) fixtures cover reopening and cancelling.

Inspect `chunk-k4y2synw.js` for the picker, `chunk-c0wv88q0.js` for custom themes and `chunk-z0vtgbmd.js` for picker shortcuts. Extend C02, C03, C09 and C10 at S2, S4 and S5.

## Acceptance

- [ ] On first run, verify the order of `auto`, `dark`, `light`, `dark-daltonized`, `light-daltonized`, `dark-ansi` and `light-ansi`. Keep onboarding offline under [ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md).
- [ ] Tab on the highlighted `/theme` completes the command. Enter opens the picker. Move focus and compare the preview, selected check mark, cursor and scrolling after resize. Esc restores the prior theme without a settings change or transcript row.
- [ ] Confirm a different theme. Compare the composer, menu, messages and diff preview immediately and after restart. Verify that `Theme` in `/config` matches the saved `theme`. Preserve unrelated settings, including `tui`.
- [ ] Test `auto` with light, dark and unavailable terminal background reports. Check color attributes separately from text with color enabled and with `NO_COLOR`. Exercise Ctrl+T and verify syntax highlighting across cancellation and restart.
- [ ] Create and edit a user theme from the picker. Compare Ctrl+E availability, `themes/<slug>.json` in the profile, `name`, `base`, `overrides` and `custom:<slug>`. Check invalid JSON, unknown colors, a missing selection, safe mode and plugin name collisions.

## Comments

Use project-owned preview text. Check [terminal rendering](../../../src/adapters/input/tui/view.rs) and [settings updates](../../../src/adapters/output/settings.rs) together. Keep platform certification with [P48](../../full-product/issues/62-certify-windows-terminal-access-and-presentation.md).
