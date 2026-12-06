# Compare the files left after exit, not transient files or write timing

Accepted 2026-12-07 under owner delegation. Source: D13 in the [wave 3 report](../../.scratch/full-product/waves/w3.md#comparator-behaviors-that-need-a-decision). Kind: parity for the file state after exit; deliberate difference for transient files and write timing.

The comparator creates and removes files during a launch:

- a temporary `claude/fswatch-probe-{hex12}/probe` under the temp directory, 0.1 to 0.3 s after the composer's first frame, kept for about 0.25 s. The directory remains only when the process exits before the probe settles ([user allow versus project deny](../../fixtures/settings/permission-allow-vs-deny-print.json));
- `sessions/{pid}.{hash}.key` in the profile, added by the time the first screen is drawn and removed at exit ([first run](../../fixtures/terminal/first-run-120x40.json));
- `sessions/{pid}.json`, added once a launch reaches the composer, rewritten twice in its first second and removed at exit ([user commands](../../fixtures/discovery/user-commands-120x40.json));
- a write to the global state file `.claude.json` about 10 s after the first frame that removes the process from `fullscreenBootPending`. A process that exits sooner does this in its exit write ([command menu](../../fixtures/discovery/slash-menu-120x40.json) `bootWrite`, [first run](../../fixtures/terminal/first-run-120x40.json)).

Some fixtures list these files as contract entries, some as timed effects, and some say they are not compared. Whether a launch's file list shows `modified sessions/{pid}.json` depends on when the observer looks (wave 3 report, finding 7).

- Compared: the persistent file state after exit, and the files a user can observe as product data.
- Not compared: `claude/fswatch-probe-{hex12}/probe`, `sessions/{pid}.{hash}.key`, and `sessions/{pid}.json` while it exists only for the launch. The time of a write relative to the first frame is not compared either.
- Ryuzi may create transient files of its own under its own paths ([ADR 0004](0004-own-profile-and-environment-namespace.md)), or none.
- Fixtures keep recording these files as timed effects that are observed but not compared, measured from the composer's first frame.
- The boot write to the global state file is compared only by the file's net content after exit, at Ryuzi's path (`~/.ryuzi.json`, ADR 0004).

Rationale: a user or a script sees what remains after exit and the product data it opens. A transient file's presence depends on when an observer looks, so it cannot be a stable contract. [ADR 0001](0001-parity-contract.md) compares observable behavior, not internal mechanisms. The net state is parity; the transient part is a deliberate difference.

## Consequences

- A comparison ignores the `added`, `modified` and `removed` entries for these files in a launch's file list, wherever a fixture lists them. Wave 4 restates them as timed effects from the composer's first frame.
- Other short-lived files that fixtures already leave out of file lists, such as `history.jsonl.lock` and the lock and temporary files of a `.claude.json` write, are transient in the same sense.
- This decision covers files only. Timed terminal rows, such as the effort notice and the agents hint, keep the rules of their fixtures.
- A forced kill leaves the session files and the `fullscreenBootPending` entry behind ([forced kill mid-frame](../../fixtures/terminal/forced-kill-mid-frame.json)). This decision does not say whether such leftovers are compared; P03, which delivers forced-kill restoration, settles it with its entry.
- P02 and P03 compare file lists under this rule.
