---
id: f15-distribution-and-support/05
type: story
title: "/release-notes shows Ryuzi's release notes"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [terminal/release-notes]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: /release-notes shows Ryuzi's release notes

## Outcome

`/release-notes` opens a picker titled `Release notes` in the reference's layout, in place of the menu entry that has no panel. The picker lists `All versions` and each version of Ryuzi's own release notes. Enter shows the notes in the transcript, and Esc closes the picker. Demo path: type `/release-notes` in the shell, press Enter on a version, and read its notes in the transcript.

## Why

R19 is `unmeasured`: Ryuzi lists the command and has no panel. Spec: f15-distribution-and-support R19. The text of the notes is Ryuzi's own (spec, Left to the builder). It describes Ryuzi's versions, so another product's changelog would be wrong for it (ADR 0003). The notes are shown to the user and are not sent to a Provider, so ADR 0025's rule about prose sent to the Provider does not decide this.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). `/release-notes` is in the command list of `crates/ryuzi-engine/src/domain/command.rs` as `View release notes`, and the shell has picker panels (for example `/permissions` and `/mcp`).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build started through the harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (interactive, 120x40, loopback only), when `/release-notes` runs, then the frames are recorded as a fixture under `tests/fixtures/`, in two cases:
  - a profile whose `cache\changelog.md` holds two versions with several items each and one version heading with no item (written with `prepare`), where the frames cover the picker, Enter on `All versions`, Enter on one version, and Esc;
  - the same profile with one version of exactly one item, to record the singular of `item`.
  Verify: manual: the fixture exists, the pull request names the recording steps and the reference build, and the ledger row of R19 names the fixture.
- [ ] AC2 Given Ryuzi's shell with its bundled notes, when `/release-notes` runs, then the picker has the recorded title, a first item `All versions` with its count of versions, then one `Version <v>` item for each version with its count of items (`1 item`, `N items`), the recorded focus and the recorded key hints (`enter` to view, `esc` to close). Verify: a test in the terminal tests at AS2 compares the layout with the fixture. The notes' own words are not compared.
- [ ] AC3 Given the picker, when Enter is pressed on a version, then the transcript gets `Version <v>:` and one `· <item>` line for each item, and when it is pressed on `All versions`, then it gets those blocks for every version, separated by an empty line, oldest version first. Esc closes the picker and adds nothing. Verify: a test in the terminal tests at AS2 compares the recorded frames.
- [ ] AC4 Given a loopback listener and no network, when `/release-notes` runs, then no connection is made and the picker still opens. Verify: a test in the terminal tests at AS2.
- [ ] AC5 Given the build, then the bundled notes hold at least one version with at least one item, and one entry is for the build's own version. A version with no item is not listed. Verify: a unit test of the notes' parser and a test that reads the bundled notes.
- [ ] AC6 The ledger row of R19 is `delivered` with the new tests as proof. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: the interactive terminal on conhost (ADR 0001) driven by `tools/conpty-capture`, compared with the frames of the fixture.

## Edge cases to pin

- A version without items is not listed, as the reference's parser drops it (`chunk-ekdz7vde.js`).
- Offline: the panel makes no request.
- The picker lists the versions newest first, and `All versions` writes them oldest first, so that the newest one stands above the prompt (`chunk-fm8xmn0j.js`, functions `W` and `S`).

## Scope

Owns: terminal/release-notes.
Touches shared: `crates/ryuzi-engine/src/domain/command.rs` and the shell's panels in `apps/cli/src/adapters/input/tui/`.
Out of scope: the notes' automatic display after an update (R16). The reference's answer for a profile with no changelog (`See the full changelog at: ` and the vendor's address, no picker) has no counterpart: Ryuzi's notes are bundled, AC5 keeps them from being empty, and Ryuzi has no changelog address to name (ADR 0023 treats a missing address the same way).

## Hints (may be stale)

The reference evidence is `chunk-fm8xmn0j.js` (the picker and the transcript text) and `chunk-ekdz7vde.js` (the changelog: it is fetched from the vendor's hosted address and cached in `cache\changelog.md` of the profile; a line `## <version>` starts a version, and each `- ` line below it is an item). The reference waits up to 500 ms for the fetch and then reads the cache. When the cache holds no version, it appends the notice `See the full changelog at: <address>` and opens no picker (`chunk-fm8xmn0j.js`, function `W`, static reading). Ryuzi fetches nothing (ADR 0076), so its notes are held in the executable.

## Open questions

None.
