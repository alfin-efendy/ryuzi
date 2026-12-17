---
id: f13-host-handoff/04
type: story
title: "The copy command offers a picker of code blocks and quotes"
status: ready-for-agent
blocked_by: [03]
covers: [R2]
areas: [clipboard/copy-picker]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: The copy command offers a picker of code blocks and quotes

## Outcome

When a reply holds code blocks or quotes, `/copy` opens the reference's picker, and `copyFullResponse` skips it. Demo path: run `/copy` on a reply with two code blocks, pick one, then choose "Always copy full response" and run `/copy` again.

## Why

Nothing records the picker or `copyFullResponse`, and Ryuzi has neither. Spec: f13-host-handoff R2.

## Interfaces

Consumes (exists at this ticket's base):
- `/copy [N]` copies the Nth latest assistant reply, the latest when N is absent (from 03)
Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's picker (its rows, its keys, `w` writing the chosen part to a file) and the `copyFullResponse` choice are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a reply with code blocks, when the user runs `/copy`, then the picker lists the full response and each block as recorded. Verify: a test at AS2 compares the screen with the fixture.
- [ ] AC3 Given the picker, when the user chooses a block, then that block is copied, and when the user presses `w`, then it is written to a file with the recorded notice. Verify: a test at AS2 reads the synthetic clipboard and the notice.
- [ ] AC4 Given the choice "Always copy full response", when it is made, then `copyFullResponse` is set in the profile's global configuration, and the next `/copy` copies the full response without the picker. Verify: a test at AS2 reads the configuration and the screen.
- [ ] AC5 The ledger row of R2 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal program at AS2 of the root spec on conhost (ADR 0001): the screen, the keys and a synthetic clipboard, against the mock Provider.

## Scope

Owns: clipboard/copy-picker.
Touches shared: the global configuration of the profile (one key).
Out of scope: the copy paths (02) and the message for a Session with no reply (03).

## Open questions

None.
