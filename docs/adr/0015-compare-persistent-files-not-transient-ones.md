# 0015. Compare the files left after exit, not transient files or write timing

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: parity for the file state after exit; deliberate difference for transient files and write timing.
- Deviates from reference: yes: transient files and write timing are not compared
- Spec: f01/R49
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The decision's timing values were restated from wave 4 evidence on 2026-12-07 as an owner edit; the decision and the comparison are unchanged.

The comparator creates and removes files during a launch:

- a temporary `claude/fswatch-probe-{hex12}/probe` under the temp directory, after the composer's first frame. The wave 4 verification rounds observed it 77–266 ms after that frame and kept 294–376 ms (the discovery run `10dee916-b101-4218-a75c-ca90a22b2e1f`, the settings and policy run `574c6ce4-2ba1-4d29-a192-7be5c1c319d0`; wave 4 report). In a launch that submits a prompt at once, it comes after the prompt's first request: the settings and policy run's `d201e6e8-1008-429e-9f0d-8fd4468ddff7` saw it 282 and 306 ms after the frame, kept 282–369 ms ([invalid project settings](../../tests/fixtures/terminal/invalid-project-settings-dialog.json) `transientTiming`). The directory remains only when the process exits before the probe settles ([user allow versus project deny](../../tests/fixtures/settings/permission-allow-vs-deny-print.json));
- `sessions/{pid}.{hash}.key` in the profile, added by the time the first screen is drawn and removed at exit ([first run](../../tests/fixtures/terminal/first-run-120x40.json));
- `sessions/{pid}.json`, created without a status before the composer's first frame (95–171 ms before it; in the classic renderer 36–38 ms after it), rewritten once at start-up with status `idle` 19–62 ms after the frame, rewritten again when a submission sets `busy` and then `idle` or `/rename` writes a name, and removed at exit (the discovery run `3790c10e-7fdf-4a25-aa05-f410118b389d` and `5efc55bc-0612-4c5c-bad2-d1797bc287fc`, 66 processes; [command menu](../../tests/fixtures/discovery/slash-menu-120x40.json) `sessionFiles`, [user commands](../../tests/fixtures/discovery/user-commands-120x40.json));
- a write to the global state file `.claude.json` about 10 s after the first frame that removes the process from `fullscreenBootPending`. A process that exits sooner does this in its exit write ([command menu](../../tests/fixtures/discovery/slash-menu-120x40.json) `bootWrite`, [first run](../../tests/fixtures/terminal/first-run-120x40.json)).

Some fixtures list these files as contract entries, some as timed effects, and some say they are not compared. Whether a launch's file list shows `modified sessions/{pid}.json` depends on when the observer looks (wave 3 report, finding 7).

## Decision

- Compared: the persistent file state after exit, and the files a user can observe as product data.
- Not compared: `claude/fswatch-probe-{hex12}/probe`, `sessions/{pid}.{hash}.key`, and `sessions/{pid}.json` while it exists only for the launch. The time of a write relative to the first frame is not compared either.
- Ryuzi may create transient files of its own under its own paths ([ADR 0004](0004-own-profile-and-environment-namespace.md)), or none.
- Fixtures keep recording these files as timed effects that are observed but not compared, measured from the composer's first frame.
- The boot write to the global state file is compared only by the file's net content after exit, at Ryuzi's path (`~/.ryuzi.json`, ADR 0004).

Rationale: a user or a script sees what remains after exit and the product data it opens. A transient file's presence depends on when an observer looks, so it cannot be a stable contract. [ADR 0001](0001-parity-contract.md) compares observable behavior, not internal mechanisms. The net state is parity; the transient part is a deliberate difference.

## Options not chosen

None recorded.

## Consequences

- A comparison ignores the `added`, `modified` and `removed` entries for these files in a launch's file list, wherever a fixture lists them. Wave 4 restates them as timed effects from the composer's first frame.
- Other short-lived files that fixtures already leave out of file lists, such as `history.jsonl.lock` and the lock and temporary files of a `.claude.json` write, are transient in the same sense.
- This decision covers files only. Timed terminal rows, such as the effort notice and the agents hint, keep the rules of their fixtures.
- A forced kill leaves the session files and the `fullscreenBootPending` entry behind ([forced kill mid-frame](../../tests/fixtures/terminal/forced-kill-mid-frame.json)). This decision does not say whether such leftovers are compared; the terminal editing work, which delivers forced-kill restoration, settles it with its entry.
- The trust dialog work and the terminal editing work compare file lists under this rule.
- What Ryuzi leaves in the temporary directory after exit is settled by [ADR 0019](0019-leave-at-most-an-empty-ryuzi-temporary-directory.md).

## Evidence

Source: D13 in the wave 3 report.
