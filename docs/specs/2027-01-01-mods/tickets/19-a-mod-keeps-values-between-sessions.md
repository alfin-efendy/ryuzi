---
id: mods/19
type: story
title: "A mod keeps values between Sessions"
status: ready-for-agent
blocked_by: [02]
covers: [R20]
areas: [mods/store]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A mod keeps values between Sessions

## Outcome

What a mod puts into `$.store` is there in the next Session, and two Sessions at once do not lose each other's values. Demo path: run a mod that counts its starts in `$.store`, twice, and read 1 and 2.

## Why

`code-modernization` remembers between Sessions what the user saw. Spec: mods R20 (`store`), and the row of the store under "Data model".

## Interfaces

Consumes (exists at this ticket's base):
- the host, with one operation for each member of `$` that Ryuzi serves (from 01)
- the table of names, with its blocks of lines (from 02)
- `plugin uninstall`, which removes the plugin's data folder or keeps it (existing).
Produces (exact, because 43 builds on it):
- `$.store` with `get`, `set`, `delete` and `keys`, kept in `plugins/store/<plugin id>.json` of the profile

## Acceptance criteria

- [ ] AC1 Given `set('a', { n: 1 })` in one Session, then `get('a')` answers an equal value in the next one, and `keys()` lists the keys in the order in which they were first set. `delete` takes a key out. Verify: a test at AS5 with two runs.
- [ ] AC2 Given a Date, an `undefined` field and a Map, then `get` answers what JSON makes of them. Given a function or a cycle, then `set` rejects and the file is unchanged. Verify: a test at AS5.
- [ ] AC3 Given `{ ifVersion }`, then `set` and `delete` act only while the key stands at that version. `get` with `{ isVersioned: true }` answers the value with its version, and 0 for a key that is not set. Verify: a test at AS5.
- [ ] AC4 Given two Sessions that each write 50 keys at once, then the file holds all 100. Given one key that both write, then the later write stands. Verify: a test at AS5 with two processes.
- [ ] AC5 Given a file that is not JSON, then every call rejects with a message that holds the file's path, and the file is unchanged afterwards. Verify: a test at AS5 that compares its bytes.
- [ ] AC6 Given a write that would make the plugin's values larger than 4 MiB of JSON, then it rejects and the file is unchanged. Verify: a test at AS5.
- [ ] AC7 Given `plugin uninstall`, then the file goes with the plugin's data folder, and stays when that folder is kept. Verify: a test at AS1 for both.

## Test seam

AS5 of the root spec with a temporary profile, and AS1 for the uninstall.

## Edge cases to pin

- A plugin id with `@` and one with characters that a file name cannot hold.
- A program that ends in the middle of a write leaves the old file or the new one, never a part of one.
- A lock that stays held: the call rejects after a bounded time and says so.

## Scope

Owns: mods/store.
Touches shared: `plugin uninstall`.
Out of scope: values that last for one Session (20).

## Open questions

None.
