---
id: f15-distribution-and-support/05
type: story
title: "/changelog shows what is new in Ryuzi and can be searched"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [terminal/release-notes]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: /changelog shows what is new in Ryuzi and can be searched

## Outcome

`/changelog` shows what is new since the last update of Ryuzi, lists its versions, and finds entries by words. `/release-notes` does the same under its old name. Demo path: type `/changelog` in the shell, press Enter on a version and read its notes, then type `/changelog agent view` and read the entries that match.

## Why

R19 is `unmeasured`: Ryuzi lists `/release-notes` and has no panel. 2.1.345 changed the command: "Changed `/release-notes` to `/changelog`, which shows what's new since your last update and can be searched; the old name still works". The strings of 2.1.358 hold "Everything new", "You updated from ", "open one version. Add a word to narrow the search, or --json to list them all.", "No changes match" and "Other changes". Spec: f15-distribution-and-support R19.

The text of the notes is Ryuzi's own (spec, Left to the builder). It describes Ryuzi's versions, so another product's changelog would be wrong for it (ADR 0003). The notes are shown to the user and are not sent to a Provider, so ADR 0025's rule about prose sent to the Provider does not decide this.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). `/release-notes` is in the command list of `crates/ryuzi-engine/src/domain/command.rs` as `View release notes`, and the shell has picker panels (for example `/permissions` and `/mcp`).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` (interactive, 120x40, loopback only) with a profile whose `cache\changelog.md` holds four versions, one of them with one item and one with none, when `/changelog` runs without an argument, with a version, with one and with two words, with words that nothing matches, and with `--json`, when `/release-notes` runs, and when the profile says that an older version ran last, then the menu rows, the frames, the keys' effects and the profile's entries are recorded, and `-p "/changelog"` with them. Verify: manual: the new fixture tests/fixtures/terminal/changelog-command-120x40.json exists and names 2.1.358, the pull request names the recording steps, and the ledger row of R19 names the fixture.
- [ ] AC2 Given Ryuzi's shell with its bundled notes, when `/changelog` runs, then the screen has the recorded layout: the first choice for everything new since the last update, the versions in the recorded order with their counts of items (`1 item`, `N items`), the recorded focus and key hints. Verify: a test in the terminal tests at AS2 compares the layout with the fixture. The notes' own words are not compared.
- [ ] AC3 Given a version or the first choice, when Enter is pressed, then the transcript gets the notes in the recorded form and order. Esc closes the picker and adds nothing. Verify: a test in the terminal tests at AS2 compares the recorded frames.
- [ ] AC4 Given words after the command, then the entries of every version that match as recorded are shown under their versions, and words without a match give the recorded line. Given `--json`, then the recorded members hold Ryuzi's entries. Verify: tests compare the fixture, with words in another letter case and in another order.
- [ ] AC5 Given a profile whose last run was of an older Ryuzi, then the recorded line names both versions and the new entries are those between them. Given a first run, then nothing counts as an update. The profile keeps the version that ran last. Verify: a test per case reads the screen and the file.
- [ ] AC6 `/release-notes` opens the same screen, and the menu lists the command under the recorded name and description. Given a loopback listener and no network, then no connection is made. Verify: tests in the terminal tests at AS2.
- [ ] AC7 Given the build, then the bundled notes hold at least one version with at least one item, and one entry is for the build's own version. A version with no item is not listed. Verify: a unit test of the notes' parser and a test that reads the bundled notes.
- [ ] AC8 The ledger row of R19 is `delivered` with the new tests as proof. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: the interactive terminal on conhost (ADR 0001) driven by `tools/conpty-capture`, compared with the frames of the fixture.

## Edge cases to pin

- A version without items is not listed, as the reference's parser drops it (`chunk-ekdz7vde.js`).
- Offline: the panel makes no request.
- The picker of 2.1.337 lists the versions newest first, and its `All versions` writes them oldest first, so that the newest one stands above the prompt (`chunk-fm8xmn0j.js`, functions `W` and `S`). The recording says what 2.1.358 does.
- A downgrade: the last run was of a newer Ryuzi.
- A search word that holds the characters of a pattern, such as `*` or `(`.

## Scope

Owns: terminal/release-notes.
Touches shared: `crates/ryuzi-engine/src/domain/command.rs` and the shell's panels in `apps/cli/src/adapters/input/tui/`.
Out of scope: showing the notes by itself after an update (R16). The reference's answer for a profile with no changelog (`See the full changelog at: ` and the vendor's address) has no counterpart: Ryuzi's notes are bundled, AC7 keeps them from being empty, and Ryuzi has no changelog address to name (ADR 0023 treats a missing address the same way).

## Hints (may be stale)

The code of 2.1.337 is `chunk-fm8xmn0j.js` (the picker and the transcript text) and `chunk-ekdz7vde.js` (the changelog: it is fetched from the vendor's hosted address and cached in `cache\changelog.md` of the profile; a line `## <version>` starts a version, and each `- ` line below it is an item). The reference waits up to 500 ms for the fetch and then reads the cache. Ryuzi fetches nothing (ADR 0076), so its notes are held in the executable.

## Open questions

None.
