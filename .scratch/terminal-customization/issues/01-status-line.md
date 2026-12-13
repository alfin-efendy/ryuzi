# Show a custom status line below the composer

ID: P56
Status: ready-for-agent
Milestone: Terminal customization
Families: F02, F03, F05, F08, F09, F12
Seams: S1, S2, S3, S4, S5
Requires gates: D0, M1
Predecessors: P03, P04
Blocked by: [Entry clearance](../spec.md#how-to-verify-each-entry) for delivery. Delegated setup also needs [P20](../../full-product/issues/34-approve-or-deny-a-particular-action.md) and [P35](../../full-product/issues/49-delegate-a-bounded-subtask.md).
Clearance: pending
Integrated: pending

## Reference

The [menu](../../../fixtures/discovery/slash-menu-120x40.json) lists `/statusline` as a prompt command. The [agent list](../../../fixtures/discovery/agent-mentions-120x40.json) includes `statusline-setup`. Test an already configured footer independently of that setup flow.

Inspect `chunk-apeq4vjx.js` for setup and command execution, `chunk-w5hzhzjk.js` for settings and `chunk-7efwbsvy.js` for the payload and footer. Extend C02, C03, C05, C08, C09 and C12 at S1–S5.

## Acceptance

- [ ] In a trusted Workspace, set `statusLine` to a project-owned test command with `type: "command"`. Capture JSON on stdin. Compare Session ID, working directories, `model.id`, `output_style.name`, `cost`, `context_window` and conditional fields. Keep credentials out of the payload.
- [ ] Change the Active Model, complete a Turn and resize. Compare event-driven refreshes with and without `refreshInterval` in seconds. A slow previous run cannot overwrite a newer result or block typing.
- [ ] Return two padded lines separated by a blank line. Compare trimming, ANSI color, horizontal `padding` and truncation against the available width. Repeat with a [tall draft](../../../fixtures/terminal/tall-draft-footer.json).
- [ ] Exercise empty output, stderr, nonzero exit, timeout and shell exit during a refresh. Check the resulting footer and child cleanup. Check zero launches before trust, with hooks disabled and in print mode. Compare safe mode with and without file-based managed settings.
- [ ] Submit `/statusline` with no argument and with a custom request. Compare shell-prompt setup, delegation, cancellation and the resulting settings diff. A denied edit leaves settings unchanged. Opening the menu starts no setup request.
- [ ] With [02](02-output-style.md), compare `output_style.name` after switching styles. With [05](05-vim.md), verify `vim.mode` follows mode changes and disappears when Vim is disabled. Check that `hideVimModeIndicator` suppresses the built-in indicator without changing the mode.

## Comments

Use the [footer layout](../../../src/adapters/input/tui/view.rs) for rendering. Keep the setup request subject to [dispatch consent](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md).
