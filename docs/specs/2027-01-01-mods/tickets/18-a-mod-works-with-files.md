---
id: mods/18
type: story
title: "A mod works with files"
status: ready-for-agent
blocked_by: [02]
covers: [R20, R21]
areas: [mods/fs]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: A mod works with files

## Outcome

A mod reads, writes, lists and moves files of the Workspace and of its own folder, without a question to the user. Demo path: run a mod that writes `notes/today.md` at `session.start` and lists `notes`, and read the file and the log.

## Why

`code-modernization` draws what it finds in `analysis/`, and `claude-security` reads the files of its scan. Spec: mods R20 (`fs`), R21.

## Interfaces

Consumes (exists at this ticket's base):
- the host, with one operation for each member of `$` that Ryuzi serves (from 01)
- the table of names, with its blocks of lines (from 02)
- The reader of instruction files, with their `@` imports (existing).
Produces (exact, because 43 to 45 build on it):
- `$.fs` with `read`, `write`, `remove`, `rename`, `copy`, `list`, `exists`, `stat` and `ancestors`
- the ending ` failed: ` and the system's code on the message of a call that the system refused

## Acceptance criteria

- [ ] AC1 Given a relative path, then it is under the Session's working directory. `read` answers the text, or `{ base64 }` with `as: 'bytes'`, and with `offset` and `length` that range of bytes. A range past the end is empty. Verify: a test at AS5 for each.
- [ ] AC2 Given `write` to a path whose folders are not there, then the folders and the file are made. `remove` takes a file, a link itself or an empty folder. `rename` moves a file and replaces one at the target. `copy` copies a file of any size and keeps its time. Verify: a test at AS5 for each, with a file of 5 MiB for `copy`.
- [ ] AC3 Given `write` with `{ ifVersion }` of the `version` that `stat` gave, then it writes while the file is unchanged and answers `{ isSet: true, version }`. After another writer changed the file it writes nothing and answers `{ isSet: false, version }`. With 0 it writes only while the file is absent. `remove` does the same with `isDeleted`. Verify: a test at AS5, and one with two Sessions that claim one file with 0, of which exactly one gets `isSet: true`.
- [ ] AC4 Given `list` of a folder with a file, a folder and a link, then the entries come by name with `kind`, `size`, `mtimeMs` and `isLink`, and the link has the kind `other`. `exists` answers `false` for a path that is not there. `stat` follows a link, and with `resolve` answers `realPath`. Verify: a test at AS5.
- [ ] AC5 Given a file that is not there, then the message of `read` and `stat` ends in ` failed: ENOENT`. Given a folder that is not empty, then `remove` ends in ` failed: ` and the system's code. Given a network path such as `\\server\share\x`, an answer over 4 MiB or a write over 4 MiB, then the call rejects, its message names the member and the reason, and nothing was read or written. Verify: a test at AS5 for each.
- [ ] AC6 Given `ancestors({ names: ['AGENTS.md'] })`, then it answers each file of that name from the file system's root down to the working directory. Each has `dir`, `name`, `content` and `parts`, and the texts of its `@` imports come after its own. `of` and `below` bound the walk as the contract says. Verify: a test at AS5 with three nested folders and one import.
- [ ] AC7 Given a deny rule for `Read(secret.txt)` and for `Write`, then the mod reads and writes that file all the same, and no question appears in any permission mode. Verify: a test at AS5 in `default` and in `plan`.

## Test seam

AS5 of the root spec: mods that work in a temporary Workspace and report with files and `$.ui.log`.

## Edge cases to pin

- A path with a drive but no separator, `C:x`, and a name that Windows reserves, such as `NUL`.
- A text that is not UTF-8 is read with the replacement character, and read as bytes it is unchanged.
- `write` to a path that is a link rejects when `ifVersion` is given.
- A mod's write to a file that the Model read before: the Model's next Edit of it is refused as after any change from outside.

## Scope

Owns: mods/fs.
Touches shared: none.
Out of scope: watching files, which is a missing part, and the store (19).

## Hints (may be stale)

- `crates/ryuzi-engine/src/adapters/output/files.rs` has no write that checks a version. `session` in `instructions.rs` reads the files with their imports and asks before it follows one that leads out of the Workspace. An import that the user has not allowed stays out of `content`.

## Open questions

None.
