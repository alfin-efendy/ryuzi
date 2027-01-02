---
id: mods/44
type: task
title: "`claude-security` shows its live map"
status: ready-for-agent
blocked_by: [43]
covers: [SC1]
areas: [mods/claude-security]
size: S
risk: medium
human_gate: review
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: `claude-security` shows its live map

## Outcome

`claude-security` 0.13.1, installed from its public marketplace without a change, shows its map while a scan runs in Ryuzi. Demo path: install it, run a scan on a small Workspace at 160 by 40, and watch the map beside the transcript.

## Why

This is the aim of the whole spec. Spec: mods SC1.

## Interfaces

Consumes (exists at this ticket's base):
- a table of names without an entry that is not yet built (from 43)
- the event `agent.spawn`, and `agentId` on `tool.call`, `turn.start` and `turn.complete` of an agent (from 12)
- `$.ui.blit` (from 30)
- the event `ui.render` for the component `AbovePrompt`, and the band that holds the rows of every mod (from 37)
Produces (exact):
- the record of the run: the commands, the screens and the faults that it found

## Acceptance criteria

- [ ] AC1 Given the plugin installed by `plugin install` from its public marketplace, then the install names no missing part, and the files in Ryuzi's folder equal those of the marketplace. Verify: the output, and a comparison of the two folders.
- [ ] AC2 Given a screen of 160 by 40 and a scan of a small Workspace on a real Provider, then the map stands beside the transcript from the scan's start to its end, and its counts change while the agents work. Verify: run by hand with pictures of the screen at the start, in the middle and at the end.
- [ ] AC3 Given a screen of 100 by 40, then the map stands above the prompt after `/claude-security-view`. Verify: run by hand with a picture.
- [ ] AC4 Given the mod's buttons, then one closes the pane and the one in the band brings it back. Verify: run by hand with pictures of both states.
- [ ] AC5 Given a fault that the run finds in Ryuzi, then it is fixed here with a test that fails without the fix, or has a ticket of its own when it is larger than this one. Verify: the list of faults in the pull request.

## Test seam

No test: the run uses a published plugin whose licence keeps its files out of the repository, and a real Provider. Each fault gets its own test at the seam of the part that it is in.

## Edge cases to pin

- The scan is stopped with Escape in the middle: the map shows the end, and the shell stays usable.

## Scope

Owns: mods/claude-security.
Touches shared: none.
Out of scope: what the scan itself finds, and a change to the plugin.

## Hints (may be stale)

- Each run costs tokens and needs the owner's yes before it starts. No picture may show an account name or a key.

## Open questions

None.
