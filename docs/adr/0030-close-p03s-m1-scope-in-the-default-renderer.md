# 0030. Close the draft-editing ticket's M1 scope in the comparator's default renderer

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: delivery scope. It changes no product behavior, so it is neither parity nor a deliberate difference. Every entry it moves out of M1 stays required for full parity.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D27 in the wave 6 report.

[ADR 0028](0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md) completes M1 once the draft-editing ticket is integrated, but does not say which draft-editing entries. The draft-editing ticket's seven recorded entries are integrated at `ca04280312e0e9f245c0473e0000f9f914b0beb1`. Four F02 fixtures on `main` are characterized but not cleared:

- [header path too long for its row](../../tests/fixtures/terminal/header-path-overflow.json), evidence `325ce115-577a-4221-b1f8-1dc7e26da03f`;
- [the classic header with a long path](../../tests/fixtures/terminal/classic-header-path.json), evidence `f13118f7-2ef7-40cc-8f81-1386cb24a47e`;
- [header paths with wide characters and spaces](../../tests/fixtures/terminal/header-wide-and-space-paths-120x40.json), evidence `f13118f7-…`;
- [the composer below 80 columns](../../tests/fixtures/terminal/composer-narrow-widths.json), evidence `f13118f7-…`.

The terminal-input characterization's wave 6 node was stopped before it committed anything, so its entries are not on `main`; wave 7 measures them again. The draft-editing ticket also implements keys that no fixture measures (the draft-editing ticket's Unverified lists, and the item the draft-editing ticket queued in the terminal-input characterization).

## Decision

**The comparator's default renderer is fullscreen.** With no `tui` key in `settings.json`, the comparator draws in the alternate screen. Fixtures that state this run condition:

- [exit paths](../../tests/fixtures/terminal/exit-paths.json): "until launch 5, the renderer setting is the default (fullscreen, in the alternate screen)";
- [the second forced-kill strike](../../tests/fixtures/terminal/forced-kill-second-strike.json): "the default renderer setting (no "tui" key in settings.json)";
- [the lone-Esc hold](../../tests/fixtures/terminal/lone-esc-hold-120x40.json): "the default fullscreen renderer".

The classic renderer appears only after `/tui classic`, which writes `"tui": "default"`, or as the fallback after a forced kill (exit paths, [forced kill mid-frame](../../tests/fixtures/terminal/forced-kill-mid-frame.json)). The classic header fixture is therefore not part of M1.

**The draft-editing ticket's M1 scope** is:

- its seven recorded entries;
- the three fixtures on `main` measured in the default renderer: header-path-overflow (the trust dialog's wrap and the composer header's cut), header-wide-and-space-paths-120x40 and composer-narrow-widths;
- The terminal-input characterization's wave 7 entries for the default renderer, once characterized:
  - console modes with Ctrl+D and after a forced kill;
  - the Esc pairs, and Esc in pickers and dialogs;
  - other keys after Esc;
  - widths below 40 columns;
  - emoji in header paths;
- fixtures, in the default renderer, for the keys the draft-editing ticket implements without one: Backspace, Delete, Right, meta-f, Ctrl+Home and Up on a draft's first row, Backspace or Delete at either end of a placeholder, the paste hint ending by any way other than Ctrl+C, and a later Esc in the Esc window after Ctrl+C.

As with the seven entries, the draft-editing ticket clears these under seeded onboarding. The onboarding screens are the workspace-trust ticket's fresh-profile entry ([ADR 0021](0021-no-start-up-reachability-check.md)). Rows that belong to a later ticket stay masked or narrowed, as the draft-editing ticket's `Blocked by:` line assigns them, and are cleared with that ticket. Examples are a model-dependent row, the command menu, and a picker that a later ticket draws. An entry that the terminal-input characterization reports blocked is not evidence: M1 stays open on it until the owner rules on that entry.

**Moved to a later draft-editing cycle, tracked under the release-scope ticket (M7):** the entries specific to the classic renderer. They are:

- the classic header fixture;
- The terminal-input characterization's classic cases: console modes in the classic renderer, the Esc pairs and other keys after Esc in the classic renderer, and the classic renderer below 80 columns;
- the classic halves of the terminal-input characterization's queued draft-editing item: the kept classic frame that `/tui fullscreen` leaves, also when it does not reach the screen's last row, the boot check when `settings.json` selects the classic renderer, and the queued keys in the classic renderer.

draft-editing entries that this list does not name are not M1 either. Examples are combining characters and other grapheme clusters in header paths, an old pending entry with a reused live process ID, and the editor name under `VISUAL` or `EDITOR`. They stay in the draft-editing ticket for a later cycle.

Rationale: M1 exists to give development a usable shell (ADR 0028), and a user meets the default renderer first. The default renderer's header, width and key contracts belong to that shell, so M1 includes them. The classic renderer is reached only by a command or after a crash. Its remaining contracts do not change whether the shell can be used for development. The release-scope ticket already holds the S2 work that needs a second pass, such as Windows Terminal, so it tracks them until a draft-editing cycle clears them.

## Options not chosen

None recorded.

## Consequences

- The delivery map's M1 sentence and exit evidence name the draft-editing ticket's M1 scope. M1 stays In progress until the command-and-mention discovery ticket and this scope are integrated on `main`.
- Wave 7's terminal-input characterization recovery measures the default-renderer entries first. Its classic cases are still measured, because they stay required for full parity.
- The draft-editing ticket records this scope. The terminal-input characterization's queued item is split by renderer, and the release-scope ticket tracks the classic entries.
- A draft-editing cycle that clears the three fixtures may start now ([ADR 0029](0029-clear-a-ticket-on-its-own-prerequisites.md)). Their contracts are on `main`, and the draft-editing ticket's predecessor, the workspace-trust ticket, is integrated.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
