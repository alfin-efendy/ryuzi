---
id: f02-terminal-interaction/02
type: story
title: "Keys are decoded as the reference decodes them"
status: ready-for-agent
blocked_by: []
covers: [R56]
areas: [input/key-decoding]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Keys are decoded as the reference decodes them

## Outcome

Keys are read as the reference reads them: a lone Esc waits for a following key, Esc and a key within the wait are Alt and that key, and AltGr text and the terminals' key encodings are decoded. Demo path: Press a lone Esc, Esc and a key, AltGr text and a kitty-encoded key in the shell and compare each with its recording.

## Why

R56 is partial: AltGr text and the kitty key encodings are not decoded as the reference decodes them. Spec: f02-terminal-interaction R56.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- What ticket 03 builds on, as this ticket's acceptance criteria state it.

## Acceptance criteria

- [ ] AC1 R56: Keys are read as the reference reads them: a lone Esc waits for a following key, Esc and a key within the wait are Alt and that key, and AltGr text and the terminals' key encodings are decoded. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R56 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: input/key-decoding.
Touches shared: none.
Out of scope: The action table and the default keys (03, 04).

## Hints (may be stale)

The reference reads keys in chunk-ajg1nr7c.js.

## Open questions

None.
