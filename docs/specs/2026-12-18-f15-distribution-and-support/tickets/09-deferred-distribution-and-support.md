---
id: f15-distribution-and-support/09
type: story
title: "Install, update, import, purge and the rest of the report wait for their phases"
status: draft
blocked_by: []
covers: [R7, R8, R10, R11, R12, R14, R15, R16, R20, R21, R24, R28]
areas: [distribution/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Install, update, import, purge and the rest of the report wait for their phases

## Outcome

The installer, the updater and its channels, import, purge, the report's installation facts, connectivity check, organization lines and warnings for other platforms, `/doctor`, `/heapdump` and the further platforms work as the reference's do. Demo path: none until the phases they wait for exist.

## Why

Every row is `deferred`. R7, R8, R11, R12, R14, R15, R16, R20 and R21 wait for the phase after the first release (product-parity/D11, D13, D14, D15, D22). R10 waits for the server and web-app phase (product-parity/D5, D10, ADR 0076). R24 and R28 wait for the further platforms phase (product-parity/D16). Spec: f15-distribution-and-support.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase that a row waits for, when that phase's spec is approved, then this story is rewritten and split by capability, and each new story's criteria are restated against that spec. Verify: read the new stories, and run `tickets.mjs check` on the folder.

## Test seam

No test: a placeholder that holds the deferred rows until their phases begin.

## Edge cases to pin

What the changelog up to 2.1.358 says of these rows, for the stories that are cut from this one:

- R7 and R15: `doctor` and `update` end their wait for an npm or git that does not answer, and say so (2.1.341).
- R10: a section on the vendor's browser extension names the policy key that disables it (2.1.353).
- R11: `/doctor prompt-audit` also checks saved memories and finds rules on the writing style (2.1.354).
- R14: `install` that Ctrl+C interrupts exits with 130 and reports no success (2.1.353).
- R16: an installed version stays when its release channel moves back to an older release, and `install <version>` still installs that one (2.1.353). The line `Auto-update failed` goes once a later check succeeds (2.1.347).
- R21: `purge` leaves and lists memory and files that another project shares, and takes the Sessions of subfolders along (2.1.353). It leaves the Sessions of a project with a similar path, as `my_app` beside `my-app` (2.1.352). It warns of transcripts of worktrees outside the folder (2.1.348) and of memory that it keeps (2.1.347). It lists what it cannot read or delete and exits with 1: a folder that cannot be read (2.1.346), a data folder that is a link (2.1.345), and on Windows one on a network share (2.1.345).
- R28: the warnings for macOS and Linux alone: the memory of the file-watching service (2.1.352), sandbox paths in the Windows form, and a managed `sandbox.enabled: false` (2.1.353). The sandbox itself is F08's, and real confinement on Windows waits as well (product-parity/D52).

## Scope

Owns: distribution/deferred.
Touches shared: none.
Out of scope: everything in the first release.

## Open questions

- The phases after the first release have no spec yet. This story is rewritten, split by capability and its criteria restated when they do.
