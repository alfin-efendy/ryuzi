---
id: f08-actions-and-tools/39
type: story
title: "A site that the sandbox blocked is asked about after the Turn"
status: cancelled
blocked_by: [19]
covers: []
areas: [sandbox/network-card]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: A site that the sandbox blocked is asked about after the Turn

## Outcome

Cancelled on 2027-01-01: the real sandbox waits until after the first release (product-parity/D52, D20 of `../spec.md`), and without one no site is blocked. Ticket 25 holds R57. The number 39 stays with this file. The rest of this file is the text before the cancellation, for the spec that takes the sandbox up again, except for the open questions.

A sandboxed command that reaches for a site nobody allowed fails at once, the blocked site stands under the command, and a card asks after the Turn. Ctrl+X O allows the site for the Session, Ctrl+X Y always, and Ctrl+X D denies it and goes on. Demo path: with the sandbox on, let the Model fetch a page with `curl`, and answer the card.

## Why

No row held the sandbox's network prompt, and later versions changed it. Spec: f08-actions-and-tools R57.

- 2.1.349: a command to a site the user has not allowed fails at once; a card asks after the Turn. Ctrl+X O allows it for this Session, Ctrl+X Y always, and the Model retries.
- 2.1.353: `ctrl+x d` denies a blocked site or command and goes on to the next prompt. The prompt is two short lines under the blocked call, and a green line confirms a site that was allowed. An "always allow" ends as soon as its rule is deleted in `/permissions`. The prompt no longer goes missing behind a queued command or message, also when several sites were blocked, and instructions for the Model no longer show in the command's output.
- 2.1.354: the "Sandbox blocked" line above the input is gone; blocked sites show under the command, and the notice that a background command ended gives their number. In the fullscreen renderer a choice can be clicked. `sandbox.filesystem.ask` names paths that sandboxed commands cannot open until the user allows them on a prompt.

The keys' names in the keybindings file, `permissionPrompt:denyBlocked` and `permissionPrompt:allowBlockedOnce`, are f02-terminal-interaction R57's.

## Interfaces

Consumes (exists at this ticket's base):
- `Bash and PowerShell commands run sandboxed under the sandbox settings` (from 19)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded at 120x40 on a computer where its sandbox runs, as ticket 19 settles it: one blocked site, three blocked sites in one command, one in a background command, one behind a queued message, and a path of `sandbox.filesystem.ask`. Each is answered with each key and, in the fullscreen renderer, with a click, and the case records the grid, the command's result, the settings files and the next request. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a sandboxed command and a site that is not allowed, then the command fails at once with the recorded result, no instruction for the Model is on the screen, and the card is drawn after the Turn as recorded. Verify: a test at the shell seam compares the fixture with a stub site on loopback.
- [ ] AC3 Given the card, then each key and each click does what the recording shows: allow for the Session, allow always with its rule saved, deny and go to the next. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given a site that was allowed always, when its rule is deleted in `/permissions`, then the next command to it is blocked without a restart. Verify: a test at the shell seam.
- [ ] AC5 Given a queued message or several blocked sites, then no card is lost. Verify: a test at the shell seam compares the fixture.
- [ ] AC6 Given a path of `sandbox.filesystem.ask`, then a sandboxed command cannot open it until the user allows it, as recorded. Verify: a test at the shell seam reads the files.
- [ ] AC7 The ledger row of R57 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the requests and the Session journal out, against the mock Provider.

## Scope

Owns: sandbox/network-card.
Touches shared: the permission prompt's place under a call, and the `/permissions` panel (F09).
Out of scope: confining a command (19), `/sandbox` (20), and the keybinding actions (F02).

## Open questions

None. The owner decided on 2027-01-01 that real confinement waits until after the first release, so no site is blocked before then.
