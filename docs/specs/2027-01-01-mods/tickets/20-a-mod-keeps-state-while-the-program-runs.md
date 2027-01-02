---
id: mods/20
type: story
title: "A mod keeps state while the program runs"
status: ready-for-agent
blocked_by: [02, 03]
covers: [R20, R25]
areas: [mods/state]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: A mod keeps state while the program runs

## Outcome

A mod keeps named values in `$.state` and uses the library `claude-code` to read and change them. They outlive `/clear`. Demo path: run a mod that counts prompts with `update($, count, n => n + 1)`, run `/clear`, send a prompt, and read that the count went on.

## Why

State is what a pane is drawn from, and `code-modernization` imports the library. Spec: mods R20 (`state`), R25 (a value without `lasts`).

## Interfaces

Consumes (exists at this ticket's base):
- the host, with one operation for each member of `$` that Ryuzi serves (from 01)
- the table of names, with its blocks of lines (from 02)
- the module name `claude-code`, which a mod may import (from 03)
Produces (exact, because 21, 31 and 41 build on it):
- `$.state` with `get` and `set`, whose values are held outside the mod's own runtime, each with a version
- the library under the name `claude-code`: `atom`, `derive`, `memberOf`, `read` and `update`

## Acceptance criteria

- [ ] AC1 Given `set(ref, value)`, then `get(ref)` answers the value and a version above 0, in the same hook, in another event and after `/clear`. A value that was never written is `undefined` at version 0. Verify: a test at AS5 and one at AS2 for `/clear`.
- [ ] AC2 Given `{ ifVersion }` of an older version, then `set` answers `isSet: false` and the value is unchanged. Verify: a test at AS5.
- [ ] AC3 Given two refs that differ only in `id`, then they are two values. Given a ref of another plugin, then `get` answers that plugin's value and `set` rejects. Given the plugin `engine`, then `get` answers `undefined` at version 0. Verify: a test at AS5 with two mods.
- [ ] AC4 Given a value of more than 100,000 characters, a 257th value, or more than 400,000 characters in all, then `set` rejects and its message names the limit. `undefined` and a function reject too. Verify: a test at AS5 at each limit and one above it.
- [ ] AC5 Given `atom`, `derive`, `memberOf`, `read` and `update`, then `read` answers the initial value before the first write, `derive` computes from its sources, `memberOf` gives the member for `e.requestId`, and `update` tries again when another write came between. Verify: a test at AS5 for each, with the calls that `code-modernization` makes rewritten in Ryuzi's own test mod.

## Test seam

AS5 of the root spec with mods that log what they read, and AS2 for `/clear`.

## Edge cases to pin

- A stored value that the mod changes in place afterwards is not changed in the store.
- `update` of 20 callers at once counts to 20.
- An atom with a `shape` takes a stored value of another shape as not set.

## Scope

Owns: mods/state.
Touches shared: the table of names and the coverage list (its own blocks).
Out of scope: `lasts: 'transcript'` (21), and a place that is drawn again after a write (31).

## Open questions

None.
