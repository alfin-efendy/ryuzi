# Select the output style for the next Turn

ID: P57
Status: ready-for-agent
Milestone: Terminal customization
Families: F03, F05, F07, F09, F10
Seams: S1, S2, S3, S4, S5
Requires gates: D0, M1, M3
Predecessors: P04, P16, P18
Blocked by: [Entry clearance](../spec.md#how-to-verify-each-entry) for delivery. Plugin cases depend on [P28](../../full-product/issues/42-install-and-remove-a-project-owned-plugin.md).
Clearance: pending
Integrated: pending

## Reference

The [argument fixture](../../../fixtures/discovery/argument-rows-and-hidden-commands-120x40.json) covers the `[style]` hint. The [stream fixture](../../../fixtures/print/stream-json-two-deltas.json) covers the default. Neither exercises switching.

Inspect `chunk-ahr09m97.js` for command results, `chunk-apeq4vjx.js` for style discovery and `chunk-ysk8xgv5.js` for the configuration panel. Extend C03, C05, C07, C09 and C10 at S1–S5.

## Acceptance

- [ ] Run `/output-style` in the terminal and through the supported non-interactive entry. Compare order, descriptions, current marker and usage for `default`, `Proactive`, `Concise`, `Explanatory` and `Learning`.
- [ ] Select `/output-style concise`, then select `Concise` again. Check case-insensitive lookup, the already-selected message and the `Output style` value in `/config`. Listing and switching alone send no Model request.
- [ ] Verify `outputStyle` in `.ryuzi/settings.local.json` after restart. Open a second Workspace. Try an unknown style, excluded local settings and a failed write. Compare messages and prove no false success or unrelated settings change.
- [ ] Load Markdown from user and project `output-styles/` folders. Compare name, description, body and `keep-coding-instructions` with duplicate names, a missing file and safe mode. Separately check plugin precedence and `force-for-plugin`.
- [ ] Send identical prompts before and after switching. Inspect the actual system blocks and reminders with a unique style marker. Check [replace and append options](../../../fixtures/context/system-prompt-options-print.json), then restore `default` and verify the marker disappears. Use Ryuzi's own built-in prose under [ADR 0044](../../../docs/adr/0044-shape-the-system-field-as-the-comparator-does.md).
- [ ] Compare `system/init.output_style` in stream-json with the effective selection. Preserve the requested output format and the Active Model.

## Comments

The [print record](../../../src/adapters/input/print/records.rs) currently emits `default` unconditionally. Check it alongside [request construction](../../../src/domain/context.rs).
