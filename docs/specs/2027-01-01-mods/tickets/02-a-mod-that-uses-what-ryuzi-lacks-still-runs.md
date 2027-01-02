---
id: mods/02
type: story
title: "A mod that uses what Ryuzi lacks still runs"
status: ready-for-agent
blocked_by: [01]
covers: [R11]
areas: [mods/names]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A mod that uses what Ryuzi lacks still runs

## Outcome

A mod that calls a member of `$` that Ryuzi does not have gets an error that names the member, and the rest of the mod runs on. Demo path: run a mod that calls `$.model.complete` inside a `try` and logs the message, and read the log.

## Why

The author and the user must see what is missing, and a mod must not stop because of it. This ticket also brings the table of names that every later ticket fills, and the test that keeps the table and the contract equal. Spec: mods R11, Testing decisions.

## Interfaces

Consumes (exists at this ticket's base):
- the QuickJS adapter for mods, with one runtime and one thread for each mod (from 01)
- the event `session.start` and the members `$.plugin`, `$.ui.log` (from 01)
- The contract `docs/specs/2027-01-01-mods/contracts/mods.d.ts` (existing).
Produces (exact, because every later ticket edits them):
- the table of names, which marks each event, member of `$`, element, element prop, global and library function of the contract as built or not yet built. Each noun, event group and element has its own block of lines
- the coverage list in the test folder: for each built name, the test that uses it
- the list of the event names of 2.1.358 that are not in the contract, so that an unknown name can be told from a missing one

## Acceptance criteria

- [ ] AC1 Given a mod that calls `$.model.complete()` and, in another test, `$.fs.read()` before that member is built, then the call throws a `TypeError` whose message holds `$.model.complete` or `$.fs.read`, and the mod's other hooks run. Verify: a test at AS5 that logs the error's name and message.
- [ ] AC2 Given `on` with an event of 2.1.358 that Ryuzi does not raise, such as `turn.step`, then the mod loads and the hook is never called. The same holds for `session.attach`, `session.detach`, `*` and `prompt.*`. Verify: a test at AS5.
- [ ] AC3 Given `on('fs.read', hook)` and a matcher with the `plugin` of another mod, then both are accepted and hear nothing. Verify: a test at AS5.
- [ ] AC4 Given the contract file, then one test reads its names and compares them with the table of names. It fails when a name stands in one and not in the other. Verify: the test, run once with a name removed from the table.
- [ ] AC5 Given a name that the table marks as built, then the coverage list names a test for it, and that test exists. Verify: a test that fails for a built name without an entry, and for an entry whose test is gone.

## Test seam

AS5 of the root spec for AC1 to AC3. The adapter's table and the coverage list as units for AC4 and AC5.

## Edge cases to pin

- `if ($.model)` finds a value, so a mod that tests for a noun before it calls goes on to the call and gets the error.
- An event name that 2.1.358 does not have is another case: the mod does not load (04).

## Hints (may be stale)

- `docs/specs/2027-01-01-mods/research/events.md` lists the event names of 2.1.358, and `research/nouns.md` the members of `$`.

## Scope

Owns: mods/names.
Touches shared: none.
Out of scope: what the install and the Errors tab list (06), and elements in a tree (24).

## Open questions

None.
