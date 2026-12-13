# Terminal customization in the Ryuzi rewrite

A developer can choose how the terminal looks, how the composer handles keys and how the Active Model receives style instructions. Use Claude Code 2.1.337 as the behavioral reference.

| Ticket | Observable result | Related work |
| --- | --- | --- |
| [01 · Status line](issues/01-status-line.md) (P56) | A trusted command receives Session data and updates the footer. | P03, P04, P20, P35 |
| [02 · Output style](issues/02-output-style.md) (P57) | The selected style reaches the next request and the reported style agrees with it. | P04, P16, P18 |
| [03 · Theme](issues/03-theme.md) (P58) | Preview a palette, cancel or save it, then reopen the terminal. | P02, P03, P04, P48 |
| [04 · Keybindings](issues/04-keybindings.md) (P59) | Edit a shortcut and use it in the intended focus context. | P03, P04, P39 |
| [05 · Vim](issues/05-vim.md) (P60) | Switch editor modes and edit multiline drafts with Vim commands. | P03, P04 |

## Starting point

The [command catalog](../../src/domain/command.rs) lists `/statusline`, `/output-style`, `/theme` and `/keybindings`. The [composer](../../src/adapters/input/tui/composer.rs) has no execution branch for them or for `/config`. Vim is an editor setting in the reference. The [discovery fixture](../../fixtures/discovery/argument-rows-and-hidden-commands-120x40.json) shows no match for `/vim` in the measured setup.

These tickets extend the [whole-product spec](../full-product/spec.md). The [ticket index](../../plans/ticket-breakdown.md) lists them as P56–P60, outside the milestone gates. They leave the published milestones and clearances unchanged. Each feature can be measured independently.

Tickets 02, 03 and 05 share the `/config` panel and its `/settings` alias. The first of these to land opens and dismisses the panel. Each adds its own setting and checks the panel, the `key=value` form and persistence against the reference. Ticket 04 covers shortcut priority in the theme picker. Ticket 05 covers shortcut priority in Vim. Ticket 01 covers both fields in the footer payload.

## How to verify each entry

1. Use the linked fixtures as the baseline. The module names in each ticket refer to static observations under the reference's `modules/` directory. Confirm each new case against the comparator before treating it as expected behavior.
2. Follow the [tracker rules](../../docs/agents/issue-tracker.md) and [delivery map](../../plans/README.md). Add missing observations to the named C tracks. Obtain clearance for each affected entry and mode under the ticket's own ID before implementing it.
3. Replay the same inputs in isolated profiles and Workspaces. Use [Ryuzi's profile](../../docs/adr/0004-own-profile-and-environment-namespace.md) and [project paths](../../docs/adr/0005-project-settings-under-ryuzi-directory.md). Keep raw captures external. Save project-owned fixtures, evidence IDs and allowed normalizations.
4. At [S2](../full-product/spec.md#testing-decisions-acceptance-seams), pair frame tests with [ConPTY](../../tools/conpty-capture/README.md) on conhost at 120x40 and 80x24. Compare cells, cursor, focus and shell restoration. Report fullscreen and classic separately. Windows Terminal proof stays with P50 under [ADR 0001](../../docs/adr/0001-parity-contract.md).
5. Record the successful case, failure or cancellation, files after restart and any unverified conditions under each ticket's Comments. Use a [recording Provider](../../tools/mock-provider/README.md) for request checks. Editing preferences alone must never send Conversation History.
