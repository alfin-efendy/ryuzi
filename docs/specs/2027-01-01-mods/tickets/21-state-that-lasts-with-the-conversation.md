---
id: mods/21
type: story
title: "State that lasts with the conversation"
status: ready-for-agent
blocked_by: [20]
covers: [R25]
areas: [mods/lasting-state]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: State that lasts with the conversation

## Outcome

A value that a mod writes with `lasts: 'transcript'` comes back when the conversation is resumed or forked, goes back with a rewind and is gone after `/clear`. Demo path: run a mod that keeps a count this way, leave the program, run `ryuzi -c`, and read the count again.

## Why

`code-modernization` keeps the signatures of a review with the conversation they belong to. Spec: mods R25, and the row of the journal under "Data model".

## Interfaces

Consumes (exists at this ticket's base):
- `$.state` with `get` and `set`, whose values are held outside the mod's own runtime, each with a version (from 20)
- The Session's journal with its reader, and resume, fork, rewind and compaction (existing).
Produces (exact, because 43 and 45 build on it):
- a new kind of journal record with `plugin`, `key`, `id` when there is one, and `value`

## Acceptance criteria

- [ ] AC1 Given `set` with `lasts: 'transcript'`, then a resume with `-c`, `-r` and inside the shell brings the value back before the mod's first hook reads it. Verify: a test at AS5 for the two options and one at AS2 for the shell.
- [ ] AC2 Given a fork, then both Sessions have the value, and a later write in one is not seen in the other. Verify: a test at AS5.
- [ ] AC3 Given three Turns that set 1, 2 and 3, when the user rewinds to before the third, then the value is 2. Verify: a test at AS2.
- [ ] AC4 Given a compaction, then the value stays. Given `/clear`, then it is gone, and a value without `lasts` stays. Verify: a test at AS5 for the compaction and one at AS2 for `/clear`.
- [ ] AC5 Given a mod that writes the value 30 times in one Turn, then the journal gains one record for it. A value that is written again without `lasts` ends with a record that has no value. Verify: a test at AS5 that reads the journal.
- [ ] AC6 Given the Ryuzi of this ticket's base, when it resumes a Session with the new record, then it opens the conversation, and it takes the permission mode from the settings when the mode was chosen before the record. Verify: run once by hand with that build, with the steps in the pull request.

## Test seam

AS5 of the root spec with a temporary profile whose journal the test reads, and AS2 for the acts of the shell.

## Edge cases to pin

- The program is ended in the middle of a Turn: the value of the last whole Turn is there.
- A mod that is no longer installed: its records stay in the journal and do no harm.
- A resume of a journal with a record whose value is over the limit drops that value and says so in the debug log.

## Scope

Owns: mods/lasting-state.
Touches shared: the journal's records, and the code of resume, fork and rewind.
Out of scope: a value that is kept between conversations (19).

## Hints (may be stale)

- `Record` in `crates/ryuzi-engine/src/domain/journal.rs`, its text form in `adapters/output/journal/`, the rewind in `implementation.rs`, and the fork in `projects.rs`. The reader stops trusting a permission mode that stands before a record it does not know.

## Open questions

None.
