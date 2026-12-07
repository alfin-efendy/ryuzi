# Close P03's M1 scope in the comparator's default renderer

Accepted 2026-12-07 under owner delegation, as an owner ruling. Source: D27 in the [wave 6 report](../../.scratch/full-product/waves/w6.md#decisions). Kind: delivery scope. It changes no product behavior, so it is neither parity nor a deliberate difference. Every entry it moves out of M1 stays required for full parity.

[ADR 0028](0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md) completes M1 once P03 is integrated, but does not say which P03 entries. [P03](../../.scratch/full-product/issues/18-edit-a-draft-and-leave-the-terminal-clean.md)'s seven recorded entries are integrated at `ca04280312e0e9f245c0473e0000f9f914b0beb1`. Four F02 fixtures on `main` are characterized but not cleared:

- [header path too long for its row](../../fixtures/terminal/header-path-overflow.json), evidence `325ce115-577a-4221-b1f8-1dc7e26da03f`;
- [the classic header with a long path](../../fixtures/terminal/classic-header-path.json), evidence `f13118f7-2ef7-40cc-8f81-1386cb24a47e`;
- [header paths with wide characters and spaces](../../fixtures/terminal/header-wide-and-space-paths-120x40.json), evidence `f13118f7-…`;
- [the composer below 80 columns](../../fixtures/terminal/composer-narrow-widths.json), evidence `f13118f7-…`.

C02's wave 6 node was stopped before it committed anything, so its entries are not on `main`; wave 7 measures them again ([ticket 02](../../.scratch/full-product/issues/02-characterize-terminal-input-and-restoration.md)). P03 also implements keys that no fixture measures (ticket 18's Unverified lists, and the item P03 queued in ticket 02).

**The comparator's default renderer is fullscreen.** With no `tui` key in `settings.json`, the comparator draws in the alternate screen. Fixtures that state this run condition:

- [exit paths](../../fixtures/terminal/exit-paths.json): "until launch 5, the renderer setting is the default (fullscreen, in the alternate screen)";
- [the second forced-kill strike](../../fixtures/terminal/forced-kill-second-strike.json): "the default renderer setting (no "tui" key in settings.json)";
- [the lone-Esc hold](../../fixtures/terminal/lone-esc-hold-120x40.json): "the default fullscreen renderer".

The classic renderer appears only after `/tui classic`, which writes `"tui": "default"`, or as the fallback after a forced kill (exit paths, [forced kill mid-frame](../../fixtures/terminal/forced-kill-mid-frame.json)). The classic header fixture is therefore not part of M1.

**P03's M1 scope** is:

- its seven recorded entries;
- the three fixtures on `main` measured in the default renderer: header-path-overflow (the trust dialog's wrap and the composer header's cut), header-wide-and-space-paths-120x40 and composer-narrow-widths;
- C02's wave 7 entries for the default renderer, once characterized:
  - console modes with Ctrl+D and after a forced kill;
  - the Esc pairs, and Esc in pickers and dialogs;
  - other keys after Esc;
  - widths below 40 columns;
  - emoji in header paths;
- fixtures, in the default renderer, for the keys P03 implements without one: Backspace, Delete, Right, meta-f, Ctrl+Home and Up on a draft's first row, Backspace or Delete at either end of a placeholder, the paste hint ending by any way other than Ctrl+C, and a later Esc in the Esc window after Ctrl+C.

As with the seven entries, P03 clears these under seeded onboarding. The onboarding screens are P02's fresh-profile entry ([ADR 0021](0021-no-start-up-reachability-check.md)). Rows that belong to a later ticket stay masked or narrowed, as ticket 18's `Blocked by:` line assigns them, and are cleared with that ticket. Examples are a model-dependent row, the command menu, and a picker that a later ticket draws. An entry that C02 reports blocked is not evidence: M1 stays open on it until the owner rules on that entry.

**Moved to a later P03 cycle, tracked under [P50](../../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md) (M7):** the entries specific to the classic renderer. They are:

- the classic header fixture;
- C02's classic cases: console modes in the classic renderer, the Esc pairs and other keys after Esc in the classic renderer, and the classic renderer below 80 columns;
- the classic halves of ticket 02's queued P03 item: the kept classic frame that `/tui fullscreen` leaves, also when it does not reach the screen's last row, the boot check when `settings.json` selects the classic renderer, and the queued keys in the classic renderer.

P03 entries that this list does not name are not M1 either. Examples are combining characters and other grapheme clusters in header paths, an old pending entry with a reused live process ID, and the editor name under `VISUAL` or `EDITOR`. They stay in P03 for a later cycle.

Rationale: M1 exists to give development a usable shell (ADR 0028), and a user meets the default renderer first. The default renderer's header, width and key contracts belong to that shell, so M1 includes them. The classic renderer is reached only by a command or after a crash. Its remaining contracts do not change whether the shell can be used for development. P50 already holds the S2 work that needs a second pass, such as Windows Terminal, so it tracks them until a P03 cycle clears them.

## Consequences

- The [delivery map](../../plans/README.md)'s M1 sentence and exit evidence name P03's M1 scope. M1 stays In progress until P04 and this scope are integrated on `main`.
- Wave 7's C02 recovery measures the default-renderer entries first. Its classic cases are still measured, because they stay required for full parity.
- Ticket 18 records this scope. Ticket 02's queued item is split by renderer, and [ticket 64](../../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md) tracks the classic entries.
- A P03 cycle that clears the three fixtures may start now ([ADR 0029](0029-clear-a-ticket-on-its-own-prerequisites.md)). Their contracts are on `main`, and P03's predecessor P02 is integrated.
