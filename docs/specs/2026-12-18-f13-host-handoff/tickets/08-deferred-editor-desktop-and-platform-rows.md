---
id: f13-host-handoff/08
type: story
title: "Hand a Session to an editor or desktop host, and the Linux and macOS terminals"
status: draft
blocked_by: []
covers: [R4, R8, R9, R10, R11, R12, R13, R14, R15, R16, R17]
areas: [host/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: Hand a Session to an editor or desktop host, and the Linux and macOS terminals

## Outcome

The editor integration (R8 to R12), the desktop handoff and the desktop host's variables (R13, R14), the desktop app's SSH connections (R16), the hidden subcommands of the editor extension and the desktop app (R17), the Linux clipboard tools (R4) and the Linux and macOS terminal choice of a deep link (R15) exist as the reference has them, for Ryuzi's own editor extension, desktop app and platforms. Ryuzi never installs the vendor's extension or opens the vendor's app (ADR 0076, product-parity/D17). Demo path: none until the specs of the server and web-app phase and of the further platforms phase exist.

## Why

R4 and R15 are deferred to the further platforms phase, and R8 to R14, R16 and R17 to the server and web-app phase. Spec: f13-host-handoff R4, R8, R9, R10, R11, R12, R13, R14, R15, R16, R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own editor extension, desktop app and further platforms, when each capability of the nine rows runs, then it behaves as the reference's row records. Verify: waits for the specs of the server and web-app phase and of the further platforms phase, which restate this criterion.
- [ ] AC2 R16: SSH connections of the desktop app (`sshConfigs`, `sshHostCommands`) and the `CLAUDE_SSH_*` variables of its remote helper; they wait for Ryuzi's own desktop app (product-parity/D17). Verify: the tests of the phase that builds them, named when the phase starts.
- [ ] AC3 R17: The hidden subcommands that the vendor's editor extension and desktop app run: `edit-memory-settings` applies one memory-settings edit read from stdin, and `worktree-hook` runs the WorktreeCreate or WorktreeRemove hooks and reports JSON; they wait for Ryuzi's own editor extension and desktop app (product-parity/D17). Verify: the tests of the phase that builds them, named when the phase starts.

## Test seam

No test: a placeholder that holds the deferred rows until the specs of their phases exist.

## Scope

Owns: host/deferred.
Touches shared: none.
Out of scope: everything before the server and web-app phase and the further platforms phase.

## Open questions

- The specs of the server and web-app phase and of the further platforms phase do not exist yet. This story is rewritten, and its criteria restated, when they are approved.
